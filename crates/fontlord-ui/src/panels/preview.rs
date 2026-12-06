//! Панель инструментов: сетка инструментов и настройки кисти.
//!
//! Заполняется агентом `ui-panels` (фаза Ф4).

use gpui::{App, Entity, IntoElement, Window};

use crate::state::AppState;

/// Отрисовка панели инструментов.
pub fn render(
    state: &Entity<AppState>,
    _window: &mut Window,
    _cx: &mut App,
) -> impl IntoElement {
    let _ = state;
    div_placeholder()
}

/// Временная заглушка панели.
fn div_placeholder() -> impl IntoElement {
    gpui::div()
}
