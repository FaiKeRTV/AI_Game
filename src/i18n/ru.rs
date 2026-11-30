use super::keys::Key;

pub fn tr(key: Key) -> &'static str {
    match key {
        Key::AppTitle => "AI_Game",
        Key::AppSubtitle => "Текстовая DND-игра с Мастером на ИИ",
        Key::Language => "Язык",
        Key::LanguageRu => "Русский",
        Key::LanguageEn => "English",
        Key::PhaseLabel => "Фаза 0: каркас",
        Key::PhaseSkeleton => "Окно, шрифты, локализация и заготовки домена готовы.",
        Key::HintNext => "Дальше: персонаж, инвентарь, время и патчи состояния.",
        Key::HintSubmit => "Enter отправляет ход, Shift+Enter — перенос строки.",
        Key::StatusHp => "HP",
        Key::StatusGold => "Золото",
        Key::StatusDay => "День",
        Key::ToastReady => "Каркас запущен.",
        Key::ToastConfigMissing => "API-ключ не задан: Мастер будет недоступен.",
        Key::Settings => "Настройки",
        Key::NewGame => "Новая игра",
        Key::Continue => "Продолжить",
        Key::Quit => "Выход",
    }
}
