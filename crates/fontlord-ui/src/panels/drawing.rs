//! Панель рисования: вкладки открытых глифов, холст и направляющие линии.

use gpui::prelude::*;
use gpui::{App, Entity, IntoElement, SharedString, Window, div, px};

use fontlord_core::metrics::FontMetrics;

use crate::panels::t;
use crate::state::AppState;
use crate::theme::Theme;

/// Отрисовка панели рисования.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let tabs = state.read(cx).open_tabs.clone();
    let current = state.read(cx).current_glyph;

    let mut tab_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .bg(theme.elevated)
        .border_b_1()
        .border_color(theme.border);

    for codepoint in tabs {
        let is_current = codepoint == current;
        let label = codepoint.to_string();
        let tab_state = state.clone();

        tab_bar = tab_bar.child(
            div()
                .id(SharedString::from(format!("glyph-tab-{codepoint}")))
                .px_2()
                .py_1()
                .rounded_sm()
                .text_sm()
                .text_color(if is_current {
                    theme.accent
                } else {
                    theme.text_muted
                })
                .bg(if is_current {
                    theme.surface
                } else {
                    theme.elevated
                })
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    tab_state.update(cx, |state, _| {
                        state.open_glyph(codepoint);
                    });
                })
                .child(label),
        );
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .child(tab_bar)
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                // Содержимое холста не выходит за границы панели.
                .overflow_hidden()
                .child(crate::canvas_view::render_canvas(state, window, cx)),
        )
        .child(render_guidelines_panel(state, cx))
}

/// Блок направляющих: переключатель показа и список рекомендуемых размеров.
fn render_guidelines_panel(state: &Entity<AppState>, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let language = state.read(cx).language;
    let show = state.read(cx).show_guidelines;
    // Берём только метрики шрифта, без копирования глифов проекта.
    let metrics = {
        let snapshot = state.read(cx);
        FontMetrics::recommended(
            snapshot.project.units_per_em,
            snapshot.project.ascender,
            snapshot.project.descender,
        )
    };

    let toggle_state = state.clone();
    let toggle = div()
        .id(SharedString::from("guidelines-toggle"))
        .debug_selector(|| "guidelines-toggle".to_string())
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            toggle_state.update(cx, |state, _| {
                state.show_guidelines = !state.show_guidelines
            });
            window.refresh();
        })
        .child(
            div()
                .w(px(12.0))
                .h(px(12.0))
                .rounded_sm()
                .border_1()
                .border_color(theme.border)
                .bg(if show { theme.accent } else { theme.surface }),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme.text)
                .child(t(language, "guidelines-toggle")),
        );

    let mut panel = div()
        .flex()
        .flex_col()
        .gap_1()
        .px_2()
        .py_2()
        .bg(theme.elevated)
        .border_t_1()
        .border_color(theme.border)
        .child(toggle)
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(t(language, "guidelines-title")),
        );

    for (key, value) in [
        ("guidelines-baseline", 0),
        ("guidelines-x-height", metrics.x_height),
        ("guidelines-cap-height", metrics.cap_height),
        ("guidelines-ascender", metrics.ascender),
        ("guidelines-descender", metrics.descender),
    ] {
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_sm()
                .child(div().text_color(theme.text_muted).child(t(language, key)))
                .child(div().text_color(theme.text).child(value.to_string())),
        );
    }

    panel
}
