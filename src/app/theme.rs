//! Стили и шрифт с кириллицей и латиницей.
//!
//! Шрифт подключается из `assets/fonts/NotoSans-Regular.ttf`, если файл есть.
//! Без файла используется встроенный шрифт egui — окно всё равно запускается.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

pub const FONT_PATH: &str = "assets/fonts/NotoSans-Regular.ttf";
const FONT_NAME: &str = "noto_sans";

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Ok(bytes) = std::fs::read(FONT_PATH) {
        fonts
            .font_data
            .insert(FONT_NAME.to_owned(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, FONT_NAME.to_owned());
        }
    } else {
        tracing::info!(path = FONT_PATH, "шрифт не найден, используется встроенный");
    }

    ctx.set_fonts(fonts);
    ctx.set_visuals(egui::Visuals::dark());
}
