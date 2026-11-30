//! Полный список строк интерфейса.
//!
//! Полнота таблиц гарантируется компилятором: `ru::tr` и `en::tr`
//! содержат `match` без ветки `_`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    AppTitle,
    AppSubtitle,
    Language,
    LanguageRu,
    LanguageEn,
    PhaseLabel,
    PhaseSkeleton,
    HintNext,
    HintSubmit,
    StatusHp,
    StatusGold,
    StatusDay,
    ToastReady,
    ToastConfigMissing,
    Settings,
    NewGame,
    Continue,
    Quit,
}

impl Key {
    pub const ALL: [Key; 18] = [
        Key::AppTitle,
        Key::AppSubtitle,
        Key::Language,
        Key::LanguageRu,
        Key::LanguageEn,
        Key::PhaseLabel,
        Key::PhaseSkeleton,
        Key::HintNext,
        Key::HintSubmit,
        Key::StatusHp,
        Key::StatusGold,
        Key::StatusDay,
        Key::ToastReady,
        Key::ToastConfigMissing,
        Key::Settings,
        Key::NewGame,
        Key::Continue,
        Key::Quit,
    ];
}
