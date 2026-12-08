//! Холст рисования: отображение глифа и работа мышью.
//!
//! Холст показывает контуры текущего глифа и позволяет рисовать кистью,
//! примитивами, стирать элементы, выделять и перемещать их, а также править
//! опорные точки кривых.

pub mod cursor;
mod handlers;
mod painting;
mod session;
pub mod tools_logic;

use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{App, Bounds, Entity, IntoElement, MouseButton, Pixels, SharedString, Window, div};

use fontlord_core::document::Project;
use fontlord_core::geometry::{Path, Point};
use fontlord_core::metrics::{FontMetrics, Guideline};
use fontlord_core::tools::{OptimizationMode, Tool};

use crate::state::AppState;
use crate::theme::Theme;

use cursor::CursorContext;
use handlers::{
    handle_key_down, handle_mouse_down, handle_mouse_move, handle_mouse_up, handle_scroll_wheel,
};
use painting::{CanvasSnapshot, CustomCursor, ElementDraw};
use session::CanvasAction;
use tools_logic::ViewTransform;

/// Идентификатор элемента холста в дереве окна.
const CANVAS_ELEMENT_ID: &str = "fontlord-canvas";

/// Как часто пересобирается живой предпросмотр росчерка кисти.
const PREVIEW_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);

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

    let mut element = canvas_container(theme)
        .cursor(cursor_style(state, cx))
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
        .on_mouse_down(MouseButton::Right, {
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
        .on_mouse_up(MouseButton::Right, {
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

/// Корневой контейнер холста.
///
/// Содержимое обрезается по границам элемента, поэтому отрисовка холста
/// (например, вертикальная направляющая начала символа) не выходит
/// за пределы холста на соседние панели.
fn canvas_container(theme: Theme) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(CANVAS_ELEMENT_ID))
        .size_full()
        .bg(theme.canvas_background)
        .overflow_hidden()
}

/// Стиль курсора холста по текущему состоянию.
fn cursor_style(state: &Entity<AppState>, cx: &mut App) -> gpui::CursorStyle {
    cursor::cursor_for(&cursor_context(state, cx))
}

/// Контекст положения указателя относительно холста.
fn cursor_context(state: &Entity<AppState>, cx: &mut App) -> CursorContext {
    let state = state.read(cx);
    let tool = state.tool.active;
    let busy = state.busy;
    let Some(cursor) = session::last_mouse() else {
        return CursorContext {
            tool,
            busy,
            ..CursorContext::default()
        };
    };

    let (origin, width, height) =
        session::with_session(|session| session.bounds).unwrap_or((Point::new(0.0, 0.0), 0.0, 0.0));
    let transform = ViewTransform::new(state.zoom, state.pan, origin, width, height);
    let font_point = transform.to_font(cursor);

    let over_selected = state
        .current_glyph()
        .and_then(|glyph| {
            tools_logic::hit_element_at(&glyph.elements, font_point, tools_logic::HIT_TOLERANCE)
        })
        .is_some_and(|id| state.selection.contains(id));

    let frame = state
        .current_glyph()
        .and_then(|glyph| tools_logic::transform_frame(glyph, state.selection.ids(), &transform));

    let over_handle = frame.as_ref().and_then(|frame| {
        tools_logic::hit_transform_handles(&frame.handles, cursor, tools_logic::HANDLE_RADIUS)
    });
    let near_frame = frame.as_ref().is_some_and(|frame| {
        tools_logic::near_frame_edge(frame.rect, cursor, tools_logic::ROTATE_RING)
    });

    CursorContext {
        tool,
        over_selected,
        over_handle,
        near_frame,
        busy,
    }
}

/// Собирает данные кадра: элементы глифа, узлы и «резиковую» фигуру.
fn build_snapshot(
    state: &Entity<AppState>,
    bounds: Bounds<Pixels>,
    cx: &mut App,
) -> CanvasSnapshot {
    let started = std::time::Instant::now();
    let snapshot = build_snapshot_inner(state, bounds, cx);
    crate::log_debug!(
        "снимок холста: {:?} элементов={} за {:?}",
        started.elapsed(),
        snapshot.elements.len(),
        snapshot.elements.len()
    );
    snapshot
}

/// Сборка данных кадра холста.
fn build_snapshot_inner(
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
        // Ключ кэша: содержимое глифа и вид холста.
        let key = session::PathCacheKey {
            content_revision: state.content_revision,
            glyph: state.current_glyph,
            transform,
        };
        let mut ids = HashSet::with_capacity(glyph.elements.len());
        for element in &glyph.elements {
            ids.insert(element.id);
            // Отпечаток контура: путь перестраивается только при его изменении.
            let content_hash = tools_logic::path_content_hash(&element.path);
            let screen_path = session::with_session(|session| {
                session
                    .path_cache
                    .get_or_build(key, element.id, content_hash, || {
                        painting::build_gpui_path(&element.path, &transform)
                    })
            });
            elements.push(ElementDraw {
                id: element.id,
                path: element.path.clone(),
                selected: state.selection.contains(element.id),
                screen_path,
            });
        }
        // Кэш не должен расти за пределы текущего глифа.
        session::with_session(|session| session.path_cache.retain_only(&ids));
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
        state.optimization,
        tools_logic::pixel_size(state.zoom),
    );
    let guidelines = guidelines_for(&state.project, state.show_guidelines);

    let frame = if state.tool.active == Tool::Transform {
        state.current_glyph().and_then(|glyph| {
            tools_logic::transform_frame(glyph, state.selection.ids(), &transform)
        })
    } else {
        None
    };

    let rubber_band = match session::with_session(|session| session.action.clone()) {
        CanvasAction::RubberBand { from, to } => {
            Some((transform.to_screen(from), transform.to_screen(to)))
        }
        _ => None,
    };

    let custom_cursor = custom_cursor(state, &frame);

    CanvasSnapshot {
        transform,
        elements,
        nodes,
        preview,
        guidelines,
        frame,
        rubber_band,
        custom_cursor,
        theme,
    }
}

/// Собственная пиктограмма курсора: поворот или ожидание.
fn custom_cursor(
    state: &AppState,
    frame: &Option<tools_logic::TransformFrame>,
) -> Option<(CustomCursor, Point)> {
    let cursor = session::last_mouse()?;
    if state.busy {
        return Some((CustomCursor::Busy, cursor));
    }
    if state.tool.active != Tool::Transform {
        return None;
    }
    let frame = frame.as_ref()?;
    if tools_logic::hit_transform_handles(&frame.handles, cursor, tools_logic::HANDLE_RADIUS)
        .is_some()
    {
        return None;
    }
    if tools_logic::near_frame_edge(frame.rect, cursor, tools_logic::ROTATE_RING) {
        return Some((CustomCursor::Rotate, cursor));
    }
    None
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

/// «Резиковая» фигура: примитив в процессе рисования или предпросмотр кисти.
fn build_preview(
    tool: Tool,
    brush_points: &[Point],
    width: f32,
    smoothing: u32,
    optimization: OptimizationMode,
    pixel_size: f32,
) -> Option<Path> {
    if tool == Tool::Brush && !brush_points.is_empty() {
        let params = session::PreviewParams {
            mode: optimization,
            width,
            smoothing,
            pixel_size,
        };
        let needs_rebuild = session::with_session(|session| {
            session
                .preview_cache
                .needs_rebuild(brush_points.len(), params, PREVIEW_INTERVAL)
        });
        if needs_rebuild {
            let path = tools_logic::stroke_to_path(
                brush_points,
                width,
                smoothing,
                optimization,
                pixel_size,
            );
            session::with_session(|session| {
                session
                    .preview_cache
                    .store(brush_points.len(), params, path.clone());
            });
            return Some(path);
        }
        return session::with_session(|session| session.preview_cache.path().cloned());
    }
    let action = session::with_session(|session| session.action.clone());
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

#[cfg(test)]
mod tests {
    use super::*;
    use fontlord_core::document::ThemeKind;
    use gpui::Overflow;

    /// Корневой элемент холста обрезает своё содержимое по своим границам.
    #[gpui::test]
    fn canvas_container_clips_content(_cx: &mut gpui::TestAppContext) {
        let mut container = canvas_container(Theme::new(ThemeKind::Dark));
        let overflow = container.style().overflow.clone();
        assert_eq!(overflow.x, Some(Overflow::Hidden), "холст обрезан по X");
        assert_eq!(overflow.y, Some(Overflow::Hidden), "холст обрезан по Y");
    }
}
