//! Асинхронный канал к Мастеру: UI не ждёт сеть и не фризит.
//!
//! Запрос уходит в отдельный поток, результат возвращается через `mpsc` и
//! опрашивается неблокирующе в `update`. Состояния — `Idle`, `Waiting`,
//! `Error`: в ошибке сохраняется действие, чтобы его можно было повторить.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::ai::{AiError, GameMaster, MasterReply, TurnContext, WorldDraft, WorldRequest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Waiting { action: String },
    Error { message: String, action: String },
}

impl SessionState {
    pub fn is_waiting(&self) -> bool {
        matches!(self, SessionState::Waiting { .. })
    }

    pub fn error(&self) -> Option<&str> {
        match self {
            SessionState::Error { message, .. } => Some(message),
            _ => None,
        }
    }

    pub fn action(&self) -> Option<&str> {
        match self {
            SessionState::Waiting { action } | SessionState::Error { action, .. } => Some(action),
            SessionState::Idle => None,
        }
    }
}

pub struct Session {
    master: Arc<dyn GameMaster>,
    rx: Option<Receiver<Result<MasterReply, AiError>>>,
    state: SessionState,
}

impl Session {
    pub fn new(master: Arc<dyn GameMaster>) -> Self {
        Self {
            master,
            rx: None,
            state: SessionState::Idle,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    pub fn is_waiting(&self) -> bool {
        self.state.is_waiting()
    }

    /// Отправляет ход; возвращает `false`, если запрос уже в пути.
    pub fn request(&mut self, context: TurnContext) -> bool {
        if self.is_waiting() {
            return false;
        }

        let action = context.action.trim().to_owned();
        let (tx, rx) = mpsc::channel();
        let master = Arc::clone(&self.master);
        std::thread::spawn(move || {
            let result = master.take_turn(&context);
            // Приёмник мог быть отброшен при закрытии окна — это не ошибка.
            let _ = tx.send(result);
        });

        self.rx = Some(rx);
        self.state = SessionState::Waiting { action };
        true
    }

    /// Неблокирующий опрос: `None` — Мастер ещё думает.
    /// Запускает генерацию мира в фоне: UI не ждёт сеть.
    pub fn spawn_world(
        master: Arc<dyn GameMaster>,
        request: WorldRequest,
    ) -> Receiver<Result<WorldDraft, AiError>> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(master.new_world(&request));
        });
        rx
    }

    pub fn poll(&mut self) -> Option<Result<MasterReply, AiError>> {
        let rx = self.rx.as_ref()?;
        match rx.try_recv() {
            Ok(result) => {
                self.rx = None;
                let action = self.state.action().unwrap_or_default().to_owned();
                self.state = match &result {
                    Ok(_) => SessionState::Idle,
                    Err(error) => SessionState::Error {
                        message: error.to_string(),
                        action,
                    },
                };
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                self.state = SessionState::Idle;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{FakeMaster, WorldDraft, WorldRequest};
    use crate::i18n::Lang;
    use std::time::{Duration, Instant};

    fn context(action: &str) -> TurnContext {
        TurnContext {
            location: "Дорога".to_owned(),
            action: action.to_owned(),
            facts: Vec::new(),
            inventory: Vec::new(),
            combat: None,
            context: String::new(),
            lang: Lang::Ru,
            outcome: None,
            genre: String::new(),
            repeated_count: 0,
        }
    }

    fn wait(session: &mut Session) -> Result<MasterReply, AiError> {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Some(result) = session.poll() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("Мастер не ответил за две секунды");
    }

    #[test]
    fn fake_master_answers_without_blocking_ui() {
        let mut session = Session::new(Arc::new(FakeMaster::default()));
        assert!(session.request(context("Осмотреться")));
        assert!(session.is_waiting());
        let reply = wait(&mut session).expect("ответ есть");
        assert!(reply.narrative.contains("Осмотреться"));
        assert_eq!(session.state(), &SessionState::Idle);
    }

    #[test]
    fn second_request_is_ignored_while_waiting() {
        let mut session = Session::new(Arc::new(SlowMaster));
        assert!(session.request(context("Ждать")));
        assert!(!session.request(context("Ещё раз")));
        assert_eq!(session.state().action(), Some("Ждать"));
        wait(&mut session).expect("ответ есть");
    }

    #[test]
    fn failure_keeps_action_for_retry() {
        let mut session = Session::new(Arc::new(BrokenMaster));
        assert!(session.request(context("Открыть дверь")));
        let error = wait(&mut session).expect_err("Мастер сломан");
        assert!(matches!(error, AiError::Network(_)));
        assert_eq!(session.state().error(), Some("сеть недоступна: нет сети"));
        assert_eq!(session.state().action(), Some("Открыть дверь"));

        // Повтор после ошибки разрешён: ожидание уже снято.
        assert!(session.request(context("Открыть дверь")));
    }

    struct SlowMaster;

    impl GameMaster for SlowMaster {
        fn new_world(&self, _request: &WorldRequest) -> Result<WorldDraft, AiError> {
            Ok(WorldDraft::default())
        }

        fn take_turn(&self, context: &TurnContext) -> Result<MasterReply, AiError> {
            std::thread::sleep(Duration::from_millis(30));
            Ok(MasterReply {
                narrative: context.action.clone(),
                ..MasterReply::default()
            })
        }
    }

    #[test]
    fn world_generation_runs_in_background() {
        let rx = Session::spawn_world(
            Arc::new(FakeMaster::default()),
            WorldRequest {
                genre: "тёмное фэнтези".to_owned(),
                ..WorldRequest::default()
            },
        );
        let draft = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("мир готов")
            .expect("мир создан");
        assert_eq!(draft.npcs.len(), 3);
    }

    struct BrokenMaster;

    impl GameMaster for BrokenMaster {
        fn new_world(&self, _request: &WorldRequest) -> Result<WorldDraft, AiError> {
            Ok(WorldDraft::default())
        }

        fn take_turn(&self, _context: &TurnContext) -> Result<MasterReply, AiError> {
            Err(AiError::Network("нет сети".to_owned()))
        }
    }
}
