use super::keys::Key;

pub fn tr(key: Key) -> &'static str {
    match key {
        Key::AppTitle => "AI_Game",
        Key::AppSubtitle => "A text DND adventure with an AI Dungeon Master",
        Key::Language => "Interface language",
        Key::LanguageRu => "Русский",
        Key::LanguageEn => "English",
        Key::PhaseLabel => "Phase 0: skeleton",
        Key::PhaseSkeleton => "Window, fonts, localization and domain stubs are in place.",
        Key::HintNext => "Next: character, inventory, time and state patches.",
        Key::HintSubmit => "Enter submits a turn, Shift+Enter inserts a line break.",
        Key::StatusHp => "HP",
        Key::StatusGold => "Gold",
        Key::StatusDay => "Day",
        Key::ToastReady => "Skeleton is running.",
        Key::ToastConfigMissing => "No API key: the Dungeon Master is unavailable.",
        Key::Settings => "Settings",
        Key::NewGame => "New game",
        Key::Continue => "Continue",
        Key::Quit => "Quit",
    }
}
