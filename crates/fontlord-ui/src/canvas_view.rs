//! Холст рисования: отображение глифа и работа мышью.
//!
//! Холст показывает контуры текущего глифа и позволяет рисовать кистью,
//! примитивами, стирать элементы, выделять и перемещать их, а также править
//! опорные точки кривых.

mod handlers;
mod painting;
mod session;
pub mod tools_logic;

use gpui::prelude::*;
use gpui::{App, Bounds, Entity, IntoElement, MouseButton, Pixels, SharedString, Window, div};

use fontlord_core::document::Project;
use fontlord_core::geometry::{Path, Point};
use fontlord_core::metrics::{FontMetrics, Guideline};
use fontlord_core::tools::Tool;

use crate::state::AppState;
use crate::theme::Theme;

use handlers::{
    handle_key_down, handle_mouse_down, handle_mouse_move, handle_mouse_up, handle_scroll_wheel,
};
use painting::{CanvasSnapshot, ElementDraw};
use session::CanvasAction;
use tools_logic::ViewTransform;

/// Идентификатор элемента холста в дереве окна.
const CANVAS_ELEMENT_ID: &str = "fontlord-canvas";

/// Отрисовка холста текущего глифа.
pub fn render_canvas(
    state: &Entity<AppState>,
    _window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);

    // Фокус холста: без него клавиши не доставляются холсту.
    let focus = state.update(cx, |state, cx| {
        state
            .canvas_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });

    let mut element = div()
        .id(SharedString::from(CANVAS_ELEMENT_ID))
        .size_full()
        .bg(theme.canvas_background)
        .track_focus(&focus);

    element = element
        .on_mouse_down(MouseButton::Left, {
            let state = state.clone();
            move |event, window, cx| handle_mouse_down(&state, event, window, cx)
        })
        .on_mouse_down(MouseButton::Middle, {
            let state = state.clone();
            move |event, window, cx| handle_mouse_down(&state, event, window, cx)
        })
        .on_mouse_move({
            let state = state.clone();
            move |event, window, cx| handle_mouse_move(&state, event, window, cx)
        })
        .on_mouse_up(MouseButton::Left, {
            let state = state.clone();
            move |event, window, cx| handle_mouse_up(&state, event, window, cx)
        })
        .on_mouse_up(MouseButton::Middle, {
            let state = state.clone();
            move |event, window, cx| handle_mouse_up(&state, event, window, cx)
        })
        .on_scroll_wheel({
            let state = state.clone();
            move |event, window, cx| handle_scroll_wheel(&state, event, window, cx)
        })
        .on_key_down({
            let state = state.clone();
            move |event, _window, cx| handle_key_down(&state, event, cx)
        });

    let prepaint_state = state.clone();
    element.child(
        gpui::canvas(
            move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut App| {
                build_snapshot(&prepaint_state, bounds, cx)
            },
            move |_bounds, snapshot: CanvasSnapshot, window: &mut Window, _cx: &mut App| {
                painting::paint_snapshot(window, &snapshot);
            },
        )
        .size_full(),
    )
}

/// Собирает данные кадра: элементы глифа, узлы и «резиновую» фигуру.
fn build_snapshot(
    state: &Entity<AppState>,
    bounds: Bounds<Pixels>,
    cx: &mut App,
) -> CanvasSnapshot {
    let (origin, width, height) = painting::canvas_bounds(bounds);
    session::with_session(|session| session.bounds = Some((origin, width, height)));

    let state = state.read(cx);
    let transform = ViewTransform::new(state.zoom, state.pan, origin, width, height);
    let theme = Theme::new(state.theme);

    let mut elements = Vec::new();
    if let Some(glyph) = state.current_glyph() {
        for element in &glyph.elements {
            elements.push(ElementDraw {
                id: element.id,
                path: element.path.clone(),
                selected: state.selection.contains(element.id),
            });
        }
    }

    let nodes = if state.tool.active == Tool::Bezier {
        collect_nodes(&elements, &state.selection)
    } else {
        Vec::new()
    };
    let preview = build_preview(
        state.tool.active,
        &state.brush_points,
        state.tool.brush.width,
        state.tool.brush.smoothing,
    );
    let guidelines = guidelines_for(&state.project, state.show_guidelines);

    CanvasSnapshot {
        transform,
        elements,
        nodes,
        preview,
        guidelines,
        theme,
    }
}

/// Направляющие линии холста для проекта.
///
/// Если направляющие выключены, список пустой.
pub fn guidelines_for(project: &Project, show: bool) -> Vec<Guideline> {
    if !show {
        return Vec::new();
    }
    FontMetrics::recommended(project.units_per_em, project.ascender, project.descender).guidelines()
}

/// Опорные точки выделенного контура — для инструмента «Bezier».
fn collect_nodes(
    elements: &[ElementDraw],
    selection: &fontlord_core::editing::selection::Selection,
) -> Vec<Point> {
    let Some(selected) = elements
        .iter()
        .find(|element| selection.contains(element.id))
        .filter(|_| selection.len() == 1)
    else {
        return Vec::new();
    };
    tools_logic::contour_nodes(&selected.path)
}

/// «Резиновая» фигура: примитив в процессе рисования или предпросмотр кисти.
fn build_preview(tool: Tool, brush_points: &[Point], width: f32, smoothing: u32) -> Option<Path> {
    if tool == Tool::Brush && !brush_points.is_empty() {
        return Some(tools_logic::stroke_to_path(brush_points, width, smoothing));
    }
    let action = session::with_session(|session| session.action);
    if let CanvasAction::Draw { from, to } = action {
        return tools_logic::shape_for(tool, from, to, width);
    }
    None
}

/// Границы холста в окне: левый верхний угол, ширина и высота.
///
/// Значение появляется после первой отрисовки холста; нужно для тестов и отладки.
pub fn canvas_bounds() -> Option<(Point, f32, f32)> {
    session::with_session(|session| session.bounds)
}
