//! Кликабельные маркеры кодекса: цвет по типу, тултип, клик открывает карточку.
//!
//! Диапазоны приходят готовыми из `Codex::find_spans`; в кадре только сборка
//! `LayoutJob` и проверка попадания курсора. Разметка в тексте не хранится.

use eframe::egui::{self, Color32, FontId, Sense, Stroke, TextFormat, TextStyle, Ui};
use uuid::Uuid;

use crate::domain::codex::{Codex, CodexKind};
use crate::i18n::Lang;
use crate::rules::codex_match::TextSpan;

use super::text;

/// Цвет и подчёркивание по типу сущности (§17.3).
pub fn color(kind: CodexKind) -> Color32 {
    match kind {
        CodexKind::Npc => Color32::from_rgb(235, 180, 120),
        CodexKind::Faction => Color32::from_rgb(190, 140, 235),
        CodexKind::Location => Color32::from_rgb(130, 210, 140),
        CodexKind::Item => Color32::from_rgb(230, 200, 90),
        CodexKind::Quest => Color32::from_rgb(110, 170, 245),
        CodexKind::Holding => Color32::from_rgb(120, 210, 205),
        CodexKind::Deity => Color32::from_rgb(240, 225, 160),
        CodexKind::Lore => Color32::from_rgb(180, 180, 190),
    }
}

/// Собирает текст с цветными фрагментами; диапазоны — байтовые смещения.
///
/// `max_width` обязателен: у `LayoutJob` по умолчанию ширина `INFINITY`,
/// поэтому готовый `Galley` не переносится и вылезает за край панели.
pub fn layout_job(
    text: &str,
    spans: &[TextSpan],
    font_id: FontId,
    text_color: Color32,
    max_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width;
    let plain = TextFormat {
        font_id: font_id.clone(),
        color: text_color,
        ..TextFormat::default()
    };

    let mut cursor = 0usize;
    for span in spans {
        let start = span.start.min(text.len());
        let end = span.end.min(text.len());
        if start < cursor
            || start > end
            || !text.is_char_boundary(start)
            || !text.is_char_boundary(end)
        {
            continue;
        }
        if start > cursor {
            job.append(&text[cursor..start], 0.0, plain.clone());
        }
        let tint = color(span.kind);
        job.append(
            &text[start..end],
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: tint,
                underline: Stroke::new(1.0_f32, tint),
                ..TextFormat::default()
            },
        );
        cursor = end;
    }
    if cursor < text.len() {
        job.append(&text[cursor..], 0.0, plain);
    }
    job
}

/// Сущность под курсором: индекс символа из `Galley` переводится в диапазон.
pub fn span_at(spans: &[TextSpan], text: &str, char_index: usize) -> Option<Uuid> {
    spans
        .iter()
        .find(|span| {
            let start = text
                .get(..span.start)
                .map_or(usize::MAX, |prefix| prefix.chars().count());
            let end = text
                .get(..span.end)
                .map_or(usize::MAX, |prefix| prefix.chars().count());
            (start..end).contains(&char_index)
        })
        .map(|span| span.entry)
}

/// Рисует нарратив с маркерами; возвращает запись кодекса, по которой кликнули.
pub fn marked_text(
    ui: &mut Ui,
    text: &str,
    spans: &[TextSpan],
    codex: &Codex,
    lang: Lang,
) -> Option<Uuid> {
    if spans.is_empty() {
        ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Wrap));
        return None;
    }

    let font_id = TextStyle::Body.resolve(ui.style());
    let width = ui.available_width().max(1.0);
    let job = layout_job(text, spans, font_id, ui.visuals().text_color(), width);
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let response =
        ui.add(egui::Label::new(egui::WidgetText::Galley(galley.clone())).sense(Sense::click()));

    let hovered = response
        .hover_pos()
        .map(|pos| galley.cursor_from_pos(pos - response.rect.min))
        .and_then(|cursor| span_at(spans, text, cursor.index))
        .and_then(|id| codex.entries().iter().find(|entry| entry.id() == id));

    let entry = hovered?;

    let tooltip = format!(
        "{}\n{} · {}",
        entry.title(),
        text::codex_kind(lang, entry.kind()),
        entry.summary()
    );
    let response = response.on_hover_text(tooltip);
    response.clicked().then_some(entry.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::codex::CodexKind;

    fn span(start: usize, end: usize, entry: u128) -> TextSpan {
        TextSpan {
            start,
            end,
            entry: Uuid::from_u128(entry),
            kind: CodexKind::Npc,
        }
    }

    #[test]
    fn spans_are_looked_up_by_char_index() {
        let text = "Дорн ждёт";
        // «Дорн» — четыре символа, но восемь байтов.
        let spans = [span(0, "Дорн".len(), 1)];
        assert_eq!(span_at(&spans, text, 0), Some(Uuid::from_u128(1)));
        assert_eq!(span_at(&spans, text, 3), Some(Uuid::from_u128(1)));
        assert_eq!(span_at(&spans, text, 4), None);
    }

    #[test]
    fn char_index_survives_multibyte_text() {
        let text = "Эй, Дорн!";
        let start = text.find("Дорн").expect("имя есть");
        let spans = [span(start, start + "Дорн".len(), 2)];
        let char_index = text[..start].chars().count();
        assert_eq!(span_at(&spans, text, char_index), Some(Uuid::from_u128(2)));
        assert_eq!(span_at(&spans, text, char_index - 1), None);
    }

    #[test]
    fn layout_job_splits_into_plain_and_marked_parts() {
        let text = "К Дорну";
        let start = text.find("Дорну").expect("имя есть");
        let spans = [span(start, text.len(), 3)];
        let job = layout_job(text, &spans, FontId::default(), Color32::WHITE, 400.0);
        assert_eq!(job.text, text);
        assert_eq!(job.sections.len(), 2);
        assert_eq!(job.sections[0].byte_range, 0..start);
        assert_eq!(job.sections[1].byte_range, start..text.len());
        assert_eq!(job.sections[1].format.color, color(CodexKind::Npc));
    }

    #[test]
    fn broken_ranges_do_not_panic() {
        let text = "Дорн";
        let spans = [span(10, 20, 4), span(1, 99, 5)];
        let job = layout_job(text, &spans, FontId::default(), Color32::WHITE, 400.0);
        assert_eq!(job.text, text);
    }

    #[test]
    fn long_marked_text_wraps_to_the_given_width() {
        let text = "Дорн долго рассказывает о ключе и о том, почему его нельзя трогать. ".repeat(4);
        let spans = [span(0, "Дорн".len(), 1)];
        let ctx = egui::Context::default();
        let mut rows = 0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let font_id = TextStyle::Body.resolve(&egui::Style::default());
            let job = layout_job(&text, &spans, font_id, Color32::WHITE, 160.0);
            let galley = ctx.fonts(|fonts| fonts.layout_job(job));
            rows = galley.rows.len();
        });
        assert!(
            rows > 1,
            "текст с маркерами обязан переноситься по ширине панели, строк: {rows}"
        );
    }
}
