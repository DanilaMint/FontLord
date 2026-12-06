//! Панели интерфейса: рисование, инструменты, выбор глифа, превью, лигатуры.

pub mod drawing;
pub mod glyph_picker;
pub mod ligatures;
pub mod preview;
pub mod tools;

use gpui::{App, AnyElement, Entity, IntoElement, Window};

use crate::dock::PanelId;
use crate::state::AppState;

/// Отрисовка панели по её идентификатору.
pub fn render_panel(
    panel: PanelId,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match panel {
        PanelId::Drawing => drawing::render(state, window, cx).into_any_element(),
        PanelId::Tools => tools::render(state, window, cx).into_any_element(),
        PanelId::GlyphPicker => glyph_picker::render(state, window, cx).into_any_element(),
        PanelId::Preview => preview::render(state, window, cx).into_any_element(),
        PanelId::Ligatures => ligatures::render(state, window, cx).into_any_element(),
    }
}
