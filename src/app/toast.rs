//! Короткие уведомления об экспорте, ошибках и статусе.

use std::time::{Duration, Instant};

pub const LIFETIME: Duration = Duration::from_secs(4);

#[derive(Debug)]
struct Toast {
    text: String,
    created: Instant,
}

#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

impl Toasts {
    pub fn push(&mut self, text: impl Into<String>) {
        self.items.push(Toast {
            text: text.into(),
            created: Instant::now(),
        });
    }

    /// Убирает устаревшие уведомления; вызывается раз в кадр.
    pub fn tick(&mut self) {
        self.items
            .retain(|toast| toast.created.elapsed() < LIFETIME);
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|toast| toast.text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_iterate() {
        let mut toasts = Toasts::default();
        toasts.push("готово");
        toasts.push("ошибка");
        assert_eq!(toasts.iter().collect::<Vec<_>>(), vec!["готово", "ошибка"]);
        assert!(!toasts.is_empty());
    }

    #[test]
    fn fresh_toasts_survive_tick() {
        let mut toasts = Toasts::default();
        toasts.push("готово");
        toasts.tick();
        assert!(!toasts.is_empty());
    }
}
