//! Панель рисования: вкладки глифов и холст.
//!
//! Холст реализуется агентом `ui-canvas` (фаза Ф3), вкладки — Lead.

use gpui::{App, Entity, IntoElement, Window};

use crate::state::AppState;

/// Отрисовка панели рисования.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    crate::canvas_view::render_canvas(state, window, cx)
}
