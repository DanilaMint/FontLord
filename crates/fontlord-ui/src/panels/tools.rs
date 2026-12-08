//! Панель инструментов: сетка инструментов и настройки кисти.
//!
//! Инструменты показываются пиктограммами; название инструмента появляется
//! рядом с кнопкой при наведении курсора.

use std::path::PathBuf;

use fontlord_core::tools::Tool;
use gpui::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::panels::icons;
use crate::panels::{FieldSpec, t, text_field};
use crate::state::AppState;
use crate::theme::Theme;

/// Размер кнопки инструмента (в пикселях).
const BUTTON_SIZE: f32 = 32.0;

/// Размер пиктограммы внутри кнопки (в пикселях).
const ICON_SIZE: f32 = 20.0;

/// Число инструментов в одной строке сетки.
const ROW_SIZE: usize = 5;

/// Шаг сетки: размер кнопки плюс зазор (в пикселях).
const CELL_PITCH: f32 = BUTTON_SIZE + 4.0;

/// Отступ панели от её края (в пикселях).
const PANEL_PADDING: f32 = 8.0;

/// Инструмент в порядке отображения: сам инструмент, ключ перевода и пиктограмма.
fn tools() -> [(Tool, &'static str, &'static str); 10] {
    [
        (Tool::Cursor, "tool-cursor", "mouse-pointer-2.svg"),
        (Tool::Brush, "tool-brush", "brush.svg"),
        (Tool::Eraser, "tool-eraser", "eraser.svg"),
        (Tool::Line, "tool-line", "minus.svg"),
        (Tool::Circle, "tool-circle", "circle.svg"),
        (Tool::Rectangle, "tool-rectangle", "square.svg"),
        (Tool::Triangle, "tool-triangle", "triangle.svg"),
        (Tool::Bezier, "tool-bezier", "pen-tool.svg"),
        (Tool::Zoom, "tool-zoom", "zoom-in.svg"),
        (Tool::Transform, "tool-transform", "scan.svg"),
    ]
}

/// Ключ перевода названия инструмента.
pub fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::Cursor => "tool-cursor",
        Tool::Brush => "tool-brush",
        Tool::Eraser => "tool-eraser",
        Tool::Line => "tool-line",
        Tool::Circle => "tool-circle",
        Tool::Rectangle => "tool-rectangle",
        Tool::Triangle => "tool-triangle",
        Tool::Bezier => "tool-bezier",
        Tool::Zoom => "tool-zoom",
        Tool::Transform => "tool-transform",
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
    let hovered = state.read(cx).hovered_tool;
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

    // Кнопки выкладываются рядами по ROW_SIZE штук: положение кнопки известно
    // заранее, поэтому подсказку можно поставить рядом с ней.
    let mut grid = div().flex().flex_col().gap_1().w_full();
    for chunk in tools().chunks(ROW_SIZE) {
        let mut row = div().flex().flex_row().gap_1();
        for (tool, key, icon) in chunk {
            let label = t(language, key);
            let icon = icon_path(icon, cx);
            row = row.child(tool_button(
                state,
                *tool,
                key,
                label,
                icon,
                *tool == active,
                theme,
            ));
        }
        grid = grid.child(row);
    }

    let content = div()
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
        ));

    div()
        .relative()
        .w_full()
        .child(content)
        .child(tooltip(hovered, language, theme))
}

/// Путь к пиктограмме инструмента, если её можно отобразить.
///
/// Если файл отсутствует или источник ресурсов его не отдаёт, возвращается
/// `None`: кнопка покажет текстовую подпись.
fn icon_path(name: &str, cx: &App) -> Option<PathBuf> {
    let path = icons::icon_path(name)?;
    icons::asset_available(&path, cx).then_some(path)
}

/// Кнопка одного инструмента.
fn tool_button(
    state: &Entity<AppState>,
    tool: Tool,
    selector: &'static str,
    label: String,
    icon: Option<PathBuf>,
    active: bool,
    theme: Theme,
) -> impl IntoElement {
    let state = state.clone();
    let selector = SharedString::from(selector.to_string());
    let hover_state = state.clone();

    div()
        .id(selector.clone())
        .debug_selector(move || selector.to_string())
        .w(px(BUTTON_SIZE))
        .h(px(BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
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
        .on_hover(move |hovered, window, cx| {
            hover_state.update(cx, |state, _| {
                if *hovered {
                    state.hovered_tool = Some(tool);
                } else if state.hovered_tool == Some(tool) {
                    state.hovered_tool = None;
                }
            });
            window.refresh();
        })
        .child(match icon {
            Some(path) => gpui::svg()
                .path(SharedString::from(path.to_string_lossy().to_string()))
                .w(px(ICON_SIZE))
                .h(px(ICON_SIZE))
                .text_color(theme.text)
                .into_any_element(),
            None => div().child(label).into_any_element(),
        })
}

/// Подсказка с названием инструмента: ставится рядом с наведённой кнопкой.
fn tooltip(
    hovered: Option<Tool>,
    language: fontlord_core::document::Language,
    theme: Theme,
) -> impl IntoElement {
    let Some(tool) = hovered else {
        return div().id(SharedString::from("tool-tooltip"));
    };
    let index = tools()
        .iter()
        .position(|(current, _, _)| *current == tool)
        .unwrap_or(0);
    let column = index % ROW_SIZE;
    let row = index / ROW_SIZE;
    let left = PANEL_PADDING + column as f32 * CELL_PITCH;
    let top = PANEL_PADDING + row as f32 * CELL_PITCH + CELL_PITCH;

    div()
        .id(SharedString::from("tool-tooltip"))
        .debug_selector(|| "tool-tooltip".to_string())
        .absolute()
        .left(px(left))
        .top(px(top))
        .px_2()
        .py_1()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .text_sm()
        .text_color(theme.text)
        .whitespace_nowrap()
        .overflow_hidden()
        .child(t(language, tool_key(tool)))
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
