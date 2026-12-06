//! Панель рисования: вкладки открытых глифов и холст.

use gpui::prelude::*;
use gpui::{App, Entity, IntoElement, SharedString, Window, div, px};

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
        .child(crate::canvas_view::render_canvas(state, window, cx))
}
