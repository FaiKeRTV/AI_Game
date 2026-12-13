//! Журнал: квесты и NPC.
//!
//! Инварианты: статус квеста двигается только вперёд, прогресс подцели
//! клэмпится в `0..=target`, имена квестов и NPC уникальны без учёта регистра.

use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum QuestStatus {
    Активен,
    Завершён,
    Провален,
    Заброшен,
}

impl QuestStatus {
    pub fn is_terminal(self) -> bool {
        !matches!(self, QuestStatus::Активен)
    }

    /// Активный квест можно закрыть любым исходом; закрытый не переоткрывается.
    pub fn can_move_to(self, next: QuestStatus) -> bool {
        self == next || (self == QuestStatus::Активен && next.is_terminal())
    }
}

/// Отношение NPC. В фазе 6 становится производным от `SubjectStanding`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Attitude {
    Friendly,
    #[default]
    Neutral,
    Hostile,
}

/// Судьба NPC: смерть и исчезновение фиксируются в состоянии, а не в тексте.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NpcStatus {
    #[default]
    Жив,
    Мёртв,
    Пропал,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Objective {
    text: String,
    current: u32,
    target: u32,
    done: bool,
}

impl Objective {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn current(&self) -> u32 {
        self.current
    }

    pub fn target(&self) -> u32 {
        self.target
    }

    pub fn is_done(&self) -> bool {
        self.done
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quest {
    id: Uuid,
    title: String,
    status: QuestStatus,
    objectives: Vec<Objective>,
}

impl Quest {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn status(&self) -> QuestStatus {
        self.status
    }

    pub fn objectives(&self) -> &[Objective] {
        &self.objectives
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Npc {
    id: Uuid,
    name: String,
    role: String,
    attitude: Attitude,
    location: Option<String>,
    knows: Vec<String>,
    met: bool,
    #[serde(default)]
    status: NpcStatus,
}

impl Npc {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    pub fn attitude(&self) -> Attitude {
        self.attitude
    }

    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    pub fn knows(&self) -> &[String] {
        &self.knows
    }

    pub fn met(&self) -> bool {
        self.met
    }

    pub fn status(&self) -> NpcStatus {
        self.status
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum JournalError {
    #[error("название квеста не может быть пустым")]
    EmptyQuestTitle,
    #[error("квест уже есть: {0}")]
    DuplicateQuest(String),
    #[error("квест не найден: {0}")]
    QuestNotFound(String),
    #[error("подцель не найдена: {0}")]
    ObjectiveNotFound(String),
    #[error("недопустимый переход статуса: {from:?} -> {to:?}")]
    IllegalStatusChange { from: QuestStatus, to: QuestStatus },
    #[error("имя NPC не может быть пустым")]
    EmptyNpcName,
    #[error("NPC не найден: {0}")]
    NpcNotFound(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Journal {
    quests: Vec<Quest>,
    npcs: Vec<Npc>,
    next_id: u64,
}

impl Journal {
    pub fn quests(&self) -> &[Quest] {
        &self.quests
    }

    pub fn npcs(&self) -> &[Npc] {
        &self.npcs
    }

    pub fn quest(&self, title: &str) -> Option<&Quest> {
        let needle = normalize(title);
        self.quests
            .iter()
            .find(|quest| normalize(&quest.title) == needle)
    }

    pub fn npc(&self, name: &str) -> Option<&Npc> {
        let needle = normalize(name);
        self.npcs.iter().find(|npc| normalize(&npc.name) == needle)
    }

    fn next_uuid(&mut self) -> Uuid {
        self.next_id += 1;
        Uuid::from_u128(u128::from(self.next_id))
    }

    /// Заводит квест; повтор названия игнорируется и возвращает существующий.
    pub fn accept_quest(
        &mut self,
        title: &str,
        objectives: Vec<(String, u32)>,
    ) -> Result<Uuid, JournalError> {
        if title.trim().is_empty() {
            return Err(JournalError::EmptyQuestTitle);
        }
        if let Some(existing) = self.quest(title) {
            return Ok(existing.id);
        }

        let id = self.next_uuid();
        let objectives = objectives
            .into_iter()
            .filter(|(text, target)| !text.trim().is_empty() && *target > 0)
            .map(|(text, target)| Objective {
                text,
                current: 0,
                target,
                done: false,
            })
            .collect();

        self.quests.push(Quest {
            id,
            title: title.trim().to_owned(),
            status: QuestStatus::Активен,
            objectives,
        });
        Ok(id)
    }

    pub fn update_quest_status(
        &mut self,
        title: &str,
        status: QuestStatus,
    ) -> Result<(), JournalError> {
        let needle = normalize(title);
        let quest = self
            .quests
            .iter_mut()
            .find(|quest| normalize(&quest.title) == needle)
            .ok_or_else(|| JournalError::QuestNotFound(title.to_owned()))?;

        if !quest.status.can_move_to(status) {
            return Err(JournalError::IllegalStatusChange {
                from: quest.status,
                to: status,
            });
        }
        quest.status = status;
        Ok(())
    }

    /// Двигает подцель; возвращает `true`, если все подцели закрыты.
    pub fn update_objective(
        &mut self,
        title: &str,
        objective: &str,
        current: u32,
    ) -> Result<bool, JournalError> {
        let needle = normalize(title);
        let quest = self
            .quests
            .iter_mut()
            .find(|quest| normalize(&quest.title) == needle)
            .ok_or_else(|| JournalError::QuestNotFound(title.to_owned()))?;

        let objective_needle = normalize(objective);
        let target = quest
            .objectives
            .iter_mut()
            .find(|item| normalize(&item.text) == objective_needle)
            .ok_or_else(|| JournalError::ObjectiveNotFound(objective.to_owned()))?;

        target.current = current.min(target.target);
        target.done = target.current >= target.target;
        Ok(quest.objectives.iter().all(|item| item.done))
    }

    /// Заводит или отмечает встречу с NPC; повтор имени не создаёт дубль.
    /// Если имя общее (путник, искатель и т.д.), проверяем также роль и локацию.
    pub fn meet_npc(
        &mut self,
        name: &str,
        role: &str,
        attitude: Attitude,
        location: Option<&str>,
    ) -> Result<Uuid, JournalError> {
        if name.trim().is_empty() {
            return Err(JournalError::EmptyNpcName);
        }

        let needle = normalize(name);
        let role_trimmed = role.trim();
        let location_owned = location.map(|s| s.trim().to_owned());

        // Ищем существующего NPC с таким же именем
        if let Some(index) = self
            .npcs
            .iter()
            .position(|npc| normalize(&npc.name) == needle)
        {
            // Если имя общее (короткое, обычное существительное), проверяем роль и локацию
            let existing_npc = &self.npcs[index];
            let is_generic_name = is_generic_npc_name(&existing_npc.name);
            
            let same_npc = if is_generic_name {
                // Для общих имён проверяем роль И локацию
                let role_matches = role_trimmed.is_empty() || existing_npc.role == role_trimmed;
                let location_matches = location_owned.is_none() 
                    || existing_npc.location.as_ref() == location_owned.as_ref();
                role_matches && location_matches
            } else {
                // Для уникальных имён считаем тем же персонажем
                true
            };

            if same_npc {
                let npc = &mut self.npcs[index];
                npc.met = true;
                if !role_trimmed.is_empty() {
                    npc.role = role_trimmed.to_owned();
                }
                if let Some(location) = location_owned {
                    npc.location = Some(location);
                }
                return Ok(npc.id);
            }
        }

        // Создаём нового NPC
        let id = self.next_uuid();
        self.npcs.push(Npc {
            id,
            name: name.trim().to_owned(),
            role: role_trimmed.to_owned(),
            attitude,
            location: location_owned,
            knows: Vec::new(),
            met: true,
            status: NpcStatus::Жив,
        });
        Ok(id)
    }

    /// Меняет статус NPC: смерть и исчезновение фиксируются движком.
    pub fn set_npc_status(&mut self, name: &str, status: NpcStatus) -> Result<(), JournalError> {
        let needle = normalize(name);
        let npc = self
            .npcs
            .iter_mut()
            .find(|npc| normalize(&npc.name) == needle)
            .ok_or_else(|| JournalError::NpcNotFound(name.to_owned()))?;
        npc.status = status;
        Ok(())
    }

    /// Добавляет знание NPC без дублей, лимит 20 записей.
    pub fn npc_knows_add(&mut self, name: &str, fact: &str) -> Result<(), JournalError> {
        let needle = normalize(name);
        let npc = self
            .npcs
            .iter_mut()
            .find(|npc| normalize(&npc.name) == needle)
            .ok_or(JournalError::EmptyNpcName)?;

        let fact = fact.trim();
        if fact.is_empty() || npc.knows.iter().any(|known| known == fact) {
            return Ok(());
        }
        if npc.knows.len() >= 20 {
            npc.knows.remove(0);
        }
        npc.knows.push(fact.to_owned());
        Ok(())
    }
}

fn normalize(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|c| match c {
            'ё' | 'Ё' => 'е',
            other => other.to_lowercase().next().unwrap_or(other),
        })
        .collect()
}

/// Проверяет, является ли имя "общим" (обычным существительным, которое может относиться к разным людям).
/// Такие имена не должны использоваться для дедупликации без проверки роли/локации.
fn is_generic_npc_name(name: &str) -> bool {
    let normalized = normalize(name);
    // Список общих имён, которые могут относиться к разным людям
    matches!(
        normalized.as_str(),
        "путник"
            | "путника"
            | "путнике"
            | "искатель"
            | "искателя"
            | "искателю"
            | "искатель приключений"
            | "незнакомец"
            | "незнакомца"
            | "незнакомцу"
            | "незнакомец в капюшоне"
            | "странник"
            | "странника"
            | "страннику"
            | "прохожий"
            | "прохожего"
            | "прохожему"
            | "гость"
            | "гостя"
            | "гостю"
            | "незнакомый"
            | "незнакомая"
            | "аноним"
            | "wanderer"
            | "adventurer"
            | "stranger"
            | "stranger in hood"
            | "traveler"
            | "traveller"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_dedupe_and_status_forward_only() {
        let mut journal = Journal::default();
        let id = journal
            .accept_quest("Найти ключ", vec![("Обыскать подвал".to_owned(), 1)])
            .expect("квест создан");
        let same = journal
            .accept_quest("  найти ключ ", vec![])
            .expect("дубль не ошибка");
        assert_eq!(id, same);
        assert_eq!(journal.quests().len(), 1);

        journal
            .update_quest_status("Найти ключ", QuestStatus::Завершён)
            .expect("активный можно закрыть");
        assert_eq!(
            journal.update_quest_status("Найти ключ", QuestStatus::Активен),
            Err(JournalError::IllegalStatusChange {
                from: QuestStatus::Завершён,
                to: QuestStatus::Активен
            })
        );
    }

    #[test]
    fn objective_progress_is_clamped() {
        let mut journal = Journal::default();
        journal
            .accept_quest("Найти ключ", vec![("Обыскать подвал".to_owned(), 2)])
            .expect("квест создан");

        assert!(
            journal
                .update_objective("Найти ключ", "Обыскать подвал", 5)
                .expect("подцель есть"),
            "единственная подцель закрыта"
        );
        let objective = &journal
            .quest("Найти ключ")
            .expect("квест есть")
            .objectives()[0];
        assert_eq!(objective.current(), 2);
        assert!(objective.is_done());
    }

    #[test]
    fn missing_quest_is_reported() {
        let mut journal = Journal::default();
        assert_eq!(
            journal.update_quest_status("Нет такого", QuestStatus::Провален),
            Err(JournalError::QuestNotFound("Нет такого".to_owned()))
        );
    }

    #[test]
    fn npc_meeting_is_idempotent() {
        let mut journal = Journal::default();
        let id = journal
            .meet_npc("Дорн", "трактирщик", Attitude::Friendly, Some("Таверна"))
            .expect("NPC создан");
        let same = journal
            .meet_npc("дорн", "", Attitude::Neutral, Some("Кухня"))
            .expect("повтор не ошибка");
        assert_eq!(id, same);
        assert_eq!(journal.npcs().len(), 1);

        let npc = journal.npc("Дорн").expect("NPC есть");
        assert_eq!(npc.role(), "трактирщик");
        assert_eq!(npc.location(), Some("Кухня"));
        assert!(npc.met());
    }

    #[test]
    fn npc_status_is_tracked() {
        let mut journal = Journal::default();
        journal
            .meet_npc("Дорн", "трактирщик", Attitude::Neutral, None)
            .expect("NPC заведён");
        assert_eq!(
            journal.npc("Дорн").expect("NPC есть").status(),
            NpcStatus::Жив
        );

        journal
            .set_npc_status("дорн", NpcStatus::Мёртв)
            .expect("статус обновлён");
        assert_eq!(
            journal.npc("Дорн").expect("NPC есть").status(),
            NpcStatus::Мёртв
        );
        assert!(journal.set_npc_status("Никто", NpcStatus::Мёртв).is_err());
    }

    #[test]
    fn npc_knowledge_has_no_duplicates() {
        let mut journal = Journal::default();
        journal
            .meet_npc("Дорн", "трактирщик", Attitude::Neutral, None)
            .expect("NPC создан");
        journal
            .npc_knows_add("Дорн", "Ключ у старосты")
            .expect("знание");
        journal
            .npc_knows_add("Дорн", "Ключ у старосты")
            .expect("повтор");
        assert_eq!(journal.npc("Дорн").expect("NPC есть").knows().len(), 1);
    }

    #[test]
    fn generic_npc_names_create_separate_entries() {
        let mut journal = Journal::default();
        
        // Первый "Путник" с ролью "путешественник"
        let id1 = journal
            .meet_npc("Путник", "путешественник", Attitude::Neutral, Some("Дорога"))
            .expect("NPC создан");
        
        // Второй "Путник" с другой ролью и локацией — должен быть отдельным NPC
        let id2 = journal
            .meet_npc("Путник", "торговец", Attitude::Friendly, Some("Таверна"))
            .expect("NPC создан");
        
        assert_ne!(id1, id2, "Общие имена с разными ролями/локациями создают разных NPC");
        assert_eq!(journal.npcs().len(), 2);
        
        // Третий "Путник" с той же ролью и локацией — должен быть тем же NPC
        let id3 = journal
            .meet_npc("Путник", "путешественник", Attitude::Neutral, Some("Дорога"))
            .expect("NPC создан");
        
        assert_eq!(id1, id3, "То же имя, роль и локация — тот же NPC");
        assert_eq!(journal.npcs().len(), 2);
    }

    #[test]
    fn english_generic_names_also_separated() {
        let mut journal = Journal::default();
        
        let id1 = journal
            .meet_npc("Wanderer", "traveler", Attitude::Neutral, Some("Road"))
            .expect("NPC created");
        
        let id2 = journal
            .meet_npc("Wanderer", "merchant", Attitude::Friendly, Some("Tavern"))
            .expect("NPC created");
        
        assert_ne!(id1, id2, "English generic names with different roles/locations create separate NPCs");
        assert_eq!(journal.npcs().len(), 2);
    }
}
