//! Панель инструментов: сетка инструментов и настройки кисти.

use fontlord_core::tools::Tool;
use gpui::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::panels::{FieldSpec, t, text_field};
use crate::state::AppState;
use crate::theme::Theme;

/// Инструменты в порядке отображения вместе с ключами перевода.
fn tools() -> [(Tool, &'static str); 8] {
    [
        Tool::Selection,
        Tool::Brush,
        Tool::Eraser,
        Tool::Line,
        Tool::Circle,
        Tool::Rectangle,
        Tool::Triangle,
        Tool::Bezier,
    ]
    .map(|tool| (tool, tool_key(tool)))
}

/// Ключ перевода названия инструмента.
pub fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Selection => "tool-selection",
        Tool::Brush => "tool-brush",
        Tool::Eraser => "tool-eraser",
        Tool::Line => "tool-line",
        Tool::Circle => "tool-circle",
        Tool::Rectangle => "tool-rectangle",
        Tool::Triangle => "tool-triangle",
        Tool::Bezier => "tool-bezier",
    }
}

/// Минимальная ширина кисти в единицах шрифта.
const MIN_BRUSH_WIDTH: u32 = 1;

/// Максимальная ширина кисти в единицах шрифта.
const MAX_BRUSH_WIDTH: u32 = 500;

/// Максимальное сглаживание кисти.
const MAX_BRUSH_SMOOTHING: u32 = 8;

/// Отрисовка панели инструментов.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let language = state.read(cx).language;
    let active = state.read(cx).tool.active;
    let width_text = state.read(cx).brush_width.clone();
    let smoothing_text = state.read(cx).brush_smoothing.clone();

    let width_focus = state.update(cx, |state, cx| {
        state
            .brush_width_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });
    let smoothing_focus = state.update(cx, |state, cx| {
        state
            .brush_smoothing_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });

    let mut grid = div().flex().flex_row().flex_wrap().gap_1().w_full();
    for (tool, key) in tools() {
        let label = t(language, key);
        grid = grid.child(tool_button(state, tool, key, label, tool == active, theme));
    }

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .w_full()
        .child(grid)
        .child(section_label(t(language, "panel-tools"), theme))
        .child(numeric_field(
            state,
            t(language, "brush-width"),
            FieldSpec {
                selector: "brush-width",
                value: width_text,
                placeholder: "0".to_string(),
                focus: width_focus,
                getter: Box::new(|state: &AppState| state.brush_width.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.brush_width = value.clone();
                    if let Ok(width) = value.trim().parse::<u32>() {
                        state.tool.brush.width =
                            width.clamp(MIN_BRUSH_WIDTH, MAX_BRUSH_WIDTH) as f32;
                    }
                }),
            },
            theme,
            window,
            cx,
        ))
        .child(numeric_field(
            state,
            t(language, "brush-smoothing"),
            FieldSpec {
                selector: "brush-smoothing",
                value: smoothing_text,
                placeholder: "0".to_string(),
                focus: smoothing_focus,
                getter: Box::new(|state: &AppState| state.brush_smoothing.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.brush_smoothing = value.clone();
                    if let Ok(smoothing) = value.trim().parse::<u32>() {
                        state.tool.brush.smoothing = smoothing.min(MAX_BRUSH_SMOOTHING);
                    }
                }),
            },
            theme,
            window,
            cx,
        ))
}

/// Кнопка одного инструмента.
fn tool_button(
    state: &Entity<AppState>,
    tool: Tool,
    selector: &'static str,
    label: String,
    active: bool,
    theme: Theme,
) -> impl IntoElement {
    let state = state.clone();
    let selector = SharedString::from(selector.to_string());

    div()
        .id(selector.clone())
        .debug_selector(move || selector.to_string())
        .w(px(68.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(if active { theme.accent } else { theme.elevated })
        .text_sm()
        .text_color(theme.text)
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| state.set_tool(tool));
            window.refresh();
        })
        .child(label)
}

/// Поле ввода числа с подписью.
fn numeric_field(
    state: &Entity<AppState>,
    label: String,
    spec: FieldSpec,
    theme: Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(div().text_sm().text_color(theme.text_muted).child(label))
        .child(text_field(state, spec, theme, window, cx))
}

/// Подпись раздела панели.
fn section_label(label: String, theme: Theme) -> impl IntoElement {
    div().text_sm().text_color(theme.text_muted).child(label)
}
