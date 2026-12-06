//! Холст рисования: отображение глифа и работа мышью.
//!
//! Реализуется агентом `ui-canvas` (фаза Ф3). Сейчас — заглушка.

use gpui::prelude::*;
use gpui::{App, Entity, IntoElement, Window};

use crate::state::AppState;

/// Отрисовка холста текущего глифа.
pub fn render_canvas(
    _state: &Entity<AppState>,
    _window: &mut Window,
    _cx: &mut App,
) -> impl IntoElement {
    gpui::div().flex_1()
}
