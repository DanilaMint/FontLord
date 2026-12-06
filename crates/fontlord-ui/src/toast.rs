//! Уведомления (тосты) в интерфейсе.

use gpui::{App, Context, Entity, IntoElement, Render, Window, div, px};
use gpui::prelude::*;

use crate::state::AppState;
use crate::theme::Theme;

/// Панель уведомлений в правом нижнем углу окна.
pub struct ToastView {
    state: Entity<AppState>,
}

impl ToastView {
    pub fn new(state: Entity<AppState>) -> Self {
        Self { state }
    }
}

impl Render for ToastView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(self.state.read(_cx).theme);
        let message = self.state.read(_cx).toast.clone();

        let Some(message) = message else {
            return div();
        };

        div()
            .absolute()
            .bottom(px(16.0))
            .right(px(16.0))
            .px_3()
            .py_2()
            .rounded_md()
            .shadow_md()
            .bg(theme.elevated)
            .border_1()
            .border_color(theme.border)
            .text_sm()
            .text_color(theme.text)
            .child(message)
    }
}
