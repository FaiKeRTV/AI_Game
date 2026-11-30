//! Корневое приложение egui: раскладка и переключение языка.

use std::time::Duration;

use eframe::egui;

use crate::ai::AiConfig;
use crate::app::toast::Toasts;
use crate::app::{focus, theme};
use crate::domain::{Character, GameState, Inventory};
use crate::i18n::{self, Key, Lang};

pub struct AiGameApp {
    lang: Lang,
    state: GameState,
    config: AiConfig,
    toasts: Toasts,
}

impl AiGameApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);

        let config = AiConfig::default();
        let mut toasts = Toasts::default();
        toasts.push(i18n::t(Lang::Ru, Key::ToastReady));
        if !config.is_ready() {
            toasts.push(i18n::t(Lang::Ru, Key::ToastConfigMissing));
        }

        Self {
            lang: Lang::Ru,
            state: demo_state(),
            config,
            toasts,
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let hero = self.state.character();
        ui.horizontal(|ui| {
            ui.label(format!(
                "{}: {}/{}",
                i18n::t(self.lang, Key::StatusHp),
                hero.hp(),
                hero.max_hp()
            ));
            ui.separator();
            ui.label(format!(
                "{}: {}",
                i18n::t(self.lang, Key::StatusGold),
                self.state.inventory().gold()
            ));
            ui.separator();
            ui.label(format!(
                "{}: {}",
                i18n::t(self.lang, Key::StatusDay),
                self.state.time().day()
            ));
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading(i18n::t(self.lang, Key::AppTitle));
            ui.label(i18n::t(self.lang, Key::AppSubtitle));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(i18n::t(self.lang, Key::Language));
                if ui
                    .selectable_label(self.lang == Lang::En, i18n::t(Lang::En, Key::LanguageEn))
                    .clicked()
                {
                    self.lang = Lang::En;
                }
                if ui
                    .selectable_label(self.lang == Lang::Ru, i18n::t(Lang::Ru, Key::LanguageRu))
                    .clicked()
                {
                    self.lang = Lang::Ru;
                }
            });
        });
        ui.add_space(4.0);
    }
}

impl eframe::App for AiGameApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.toasts.tick();

        egui::TopBottomPanel::top("header").show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::top("status_bar").show(ctx, |ui| self.status_bar(ui));

        egui::TopBottomPanel::bottom("toasts").show(ctx, |ui| {
            for text in self.toasts.iter() {
                ui.label(text);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(i18n::t(self.lang, Key::PhaseLabel));
            ui.label(i18n::t(self.lang, Key::PhaseSkeleton));
            ui.separator();
            ui.label(i18n::t(self.lang, Key::HintNext));
            ui.label(focus::submit_hint(self.lang));
            ui.separator();
            ui.weak(format!(
                "{}: {}",
                i18n::t(self.lang, Key::Settings),
                self.config.model
            ));
        });

        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

fn demo_state() -> GameState {
    let hero = Character::new("Кейл из Тарна", [14, 12, 13, 10, 15, 8], 45, 15)
        .expect("демо-герой всегда валиден");
    let mut inventory = Inventory::new(60.0);
    inventory.earn(12);
    GameState::new(hero, inventory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_state_is_valid() {
        let state = demo_state();
        assert_eq!(state.character().name(), "Кейл из Тарна");
        assert_eq!(state.character().hp(), 45);
        assert_eq!(state.inventory().gold(), 12);
        assert_eq!(state.time().day(), 1);
    }
}
