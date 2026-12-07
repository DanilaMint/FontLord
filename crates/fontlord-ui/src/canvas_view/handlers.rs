//! Обработка событий мыши на холсте: рисование, выделение, перемещение, зум.

use gpui::{
    App, Entity, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ScrollDelta, ScrollWheelEvent, Window,
};

use fontlord_core::document::{ElementId, ElementKind};
use fontlord_core::geometry::Point;
use fontlord_core::tools::Tool;
use fontlord_core::tools::hittest::hit_test_element;

use crate::state::AppState;

use super::session::{self, CanvasAction};
use super::tools_logic::{self, HIT_TOLERANCE, ViewTransform};

/// Экранная точка мыши в единицах шрифта.
pub(super) fn font_point(
    state: &Entity<AppState>,
    screen: Point,
    window: &mut Window,
    cx: &mut App,
) -> Point {
    let (origin, width, height) =
        session::with_session(|session| session.bounds).unwrap_or_else(|| {
            let size = window.viewport_size();
            (
                Point::new(0.0, 0.0),
                f32::from(size.width),
                f32::from(size.height),
            )
        });
    let state = state.read(cx);
    let transform = ViewTransform::new(state.zoom, state.pan, origin, width, height);
    transform.to_font(screen)
}

/// Нажатие кнопки мыши.
pub(super) fn handle_mouse_down(
    state: &Entity<AppState>,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    // Клик по холсту переводит фокус на холст: иначе клавиши (например Delete)
    // не доставляются его обработчику.
    let canvas_focus = state.read(cx).canvas_focus.clone();
    if let Some(handle) = canvas_focus {
        window.focus(&handle);
    }

    let screen = Point::new(f32::from(event.position.x), f32::from(event.position.y));
    let point = font_point(state, screen, window, cx);

    match event.button {
        MouseButton::Middle => {
            session::with_session(|session| session.action = CanvasAction::Pan { last: point });
        }
        MouseButton::Left => handle_left_down(state, point, event.modifiers.shift, cx),
        _ => {}
    }
    // Холст перерисовывается, чтобы показать «резиновую» фигуру и новый вид.
    cx.notify(state.entity_id());
}

/// Нажатие левой кнопки мыши — начало работы инструмента.
fn handle_left_down(state: &Entity<AppState>, point: Point, shift: bool, cx: &mut App) {
    let tool = state.read(cx).tool.active;
    match tool {
        Tool::Brush => {
            state.update(cx, |state, _| {
                state.brush_points.clear();
                state.brush_points.push(point);
            });
        }
        Tool::Eraser => erase_at(state, point, cx),
        Tool::Selection => {
            select_at(state, point, shift, cx);
            session::with_session(|session| {
                session.action = CanvasAction::MoveSelection { last: point };
            });
        }
        Tool::Bezier => start_node_drag(state, point, cx),
        _ => {
            session::with_session(|session| {
                session.action = CanvasAction::Draw {
                    from: point,
                    to: point,
                };
            });
        }
    }
}

/// Движение мыши: рисование, перемещение, панорамирование.
pub(super) fn handle_mouse_move(
    state: &Entity<AppState>,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let screen = Point::new(f32::from(event.position.x), f32::from(event.position.y));
    let point = font_point(state, screen, window, cx);
    let action = session::with_session(|session| session.action);

    let pressed = event.pressed_button;
    match action {
        CanvasAction::Pan { last } => {
            if pressed != Some(MouseButton::Middle) {
                return;
            }
            let zoom = state.read(cx).zoom.max(0.001);
            let delta = Point::new(-(screen.x - last.x) / zoom, -(screen.y - last.y) / zoom);
            state.update(cx, |state, _| state.pan = state.pan + delta);
            session::with_session(|session| session.action = CanvasAction::Pan { last: screen });
        }
        CanvasAction::Draw { from, .. } => {
            session::with_session(|session| {
                session.action = CanvasAction::Draw { from, to: point }
            });
        }
        CanvasAction::MoveSelection { last } => {
            if pressed != Some(MouseButton::Left) {
                return;
            }
            let delta = point - last;
            state.update(cx, |state, _| state.move_selection(delta));
            session::with_session(|session| {
                session.action = CanvasAction::MoveSelection { last: point };
            });
        }
        CanvasAction::MoveNode {
            element,
            contour,
            node,
            last,
        } => {
            if pressed != Some(MouseButton::Left) {
                return;
            }
            let delta = point - last;
            move_node(state, element, contour, node, delta, cx);
            session::with_session(|session| {
                session.action = CanvasAction::MoveNode {
                    element,
                    contour,
                    node,
                    last: point,
                };
            });
        }
        CanvasAction::Idle => continue_with_tool(state, event, point, cx),
    }
    // Холст перерисовывается, чтобы показать «резиновую» фигуру и новый вид.
    cx.notify(state.entity_id());
}

/// Продолжение работы кисти и ластика при зажатой кнопке.
fn continue_with_tool(
    state: &Entity<AppState>,
    event: &MouseMoveEvent,
    point: Point,
    cx: &mut App,
) {
    if event.pressed_button != Some(MouseButton::Left) {
        return;
    }
    let tool = state.read(cx).tool.active;
    match tool {
        Tool::Brush => {
            state.update(cx, |state, _| state.brush_points.push(point));
        }
        Tool::Eraser => erase_at(state, point, cx),
        _ => {}
    }
}

/// Отпускание кнопки мыши — завершение работы инструмента.
pub(super) fn handle_mouse_up(
    state: &Entity<AppState>,
    event: &MouseUpEvent,
    _window: &mut Window,
    cx: &mut App,
) {
    if event.button == MouseButton::Middle {
        session::reset_action();
        return;
    }
    let action = session::with_session(|session| session.action);
    let tool = state.read(cx).tool.active;

    match action {
        CanvasAction::Draw { from, to } => {
            let width = state.read(cx).tool.brush.width;
            if let Some(path) = tools_logic::shape_for(tool, from, to, width) {
                state.update(cx, |state, _| state.add_element(ElementKind::Shape, path));
            }
        }
        CanvasAction::Idle if tool == Tool::Brush => finish_stroke(state, cx),
        _ => {}
    }
    session::reset_action();
    // Холст перерисовывается после завершения работы инструмента.
    cx.notify(state.entity_id());
}

/// Завершение росчерка кисти: строим контур и добавляем элемент в глиф.
fn finish_stroke(state: &Entity<AppState>, cx: &mut App) {
    let (points, width, smoothing) = {
        let state = state.read(cx);
        (
            state.brush_points.clone(),
            state.tool.brush.width,
            state.tool.brush.smoothing,
        )
    };
    let path = tools_logic::stroke_to_path(&points, width, smoothing);
    state.update(cx, |state, _| {
        state.brush_points.clear();
        state.add_element(ElementKind::Brush, path);
    });
}

/// Выбор элемента под точкой; `shift` переключает элемент в выделении.
fn select_at(state: &Entity<AppState>, point: Point, shift: bool, cx: &mut App) {
    state.update(cx, |state, _| {
        let hit = state
            .current_glyph()
            .and_then(|glyph| tools_logic::hit_element_at(&glyph.elements, point, HIT_TOLERANCE));
        match hit {
            Some(id) => {
                if shift {
                    state.selection.toggle(id);
                } else {
                    state.selection.select_only(id);
                }
            }
            None => {
                if !shift {
                    state.selection.clear();
                }
            }
        }
    });
}

/// Ластик: удаление элементов, по которым попали.
fn erase_at(state: &Entity<AppState>, point: Point, cx: &mut App) {
    state.update(cx, |state, _| {
        let hits: Vec<ElementId> = state
            .current_glyph()
            .map(|glyph| {
                glyph
                    .elements
                    .iter()
                    .filter(|element| hit_test_element(element, point, HIT_TOLERANCE))
                    .map(|element| element.id)
                    .collect()
            })
            .unwrap_or_default();
        if hits.is_empty() {
            return;
        }
        state.selection.clear();
        for id in hits {
            state.selection.add(id);
        }
        state.delete_selection();
    });
}

/// Начало перетаскивания опорной точки кривой.
fn start_node_drag(state: &Entity<AppState>, point: Point, cx: &mut App) {
    let hit = state.update(cx, |state, _| {
        let hit = state
            .current_glyph()
            .and_then(|glyph| tools_logic::hit_element_at(&glyph.elements, point, HIT_TOLERANCE));
        if let Some(id) = hit {
            state.selection.select_only(id);
        }
        hit
    });

    let Some(element) = hit else {
        return;
    };
    let node = state.update(cx, |state, _| {
        state.current_glyph().and_then(|glyph| {
            glyph
                .elements
                .iter()
                .find(|candidate| candidate.id == element)
                .and_then(|candidate| {
                    tools_logic::nearest_node(&candidate.path, point, HIT_TOLERANCE)
                })
        })
    });

    if let Some((contour, node)) = node {
        session::with_session(|session| {
            session.action = CanvasAction::MoveNode {
                element,
                contour,
                node,
                last: point,
            };
        });
    }
}

/// Перемещение опорной точки кривой с обновлением пути элемента.
fn move_node(
    state: &Entity<AppState>,
    element: ElementId,
    contour: usize,
    node: usize,
    delta: Point,
    cx: &mut App,
) {
    state.update(cx, |app_state, _| {
        if let Some(before) = app_state.current_glyph().cloned() {
            app_state.push_history(&before);
        }
        let codepoint = app_state.current_glyph;
        let glyph = app_state.project.glyph_mut_or_create(codepoint);
        if let Some(item) = glyph.elements.iter_mut().find(|item| item.id == element) {
            tools_logic::move_node(&mut item.path, contour, node, delta);
        }
    });
}

/// Масштабирование холста колёсиком мыши с зажатым Ctrl.
pub(super) fn handle_scroll_wheel(
    state: &Entity<AppState>,
    event: &ScrollWheelEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if !event.modifiers.control {
        return;
    }
    let lines = match event.delta {
        ScrollDelta::Lines(delta) => delta.y,
        ScrollDelta::Pixels(delta) => f32::from(delta.y) / 40.0,
    };
    if lines.abs() < f32::EPSILON {
        return;
    }
    let factor = 1.1f32.powf(lines);
    let screen = Point::new(f32::from(event.position.x), f32::from(event.position.y));
    let (origin, width, height) =
        session::with_session(|session| session.bounds).unwrap_or_else(|| {
            let size = window.viewport_size();
            (
                Point::new(0.0, 0.0),
                f32::from(size.width),
                f32::from(size.height),
            )
        });
    let transform = {
        let state = state.read(cx);
        ViewTransform::new(state.zoom, state.pan, origin, width, height)
    };
    let zoomed = transform.zoomed_at(screen, factor);
    state.update(cx, |state, _| {
        state.zoom = zoomed.zoom;
        state.pan = zoomed.pan;
    });
}

/// Клавиши удаления выделенных элементов.
const DELETE_KEYS: [&str; 2] = ["delete", "backspace"];

/// Обработка клавиатуры: удаление выделенных элементов.
pub(super) fn handle_key_down(state: &Entity<AppState>, event: &KeyDownEvent, cx: &mut App) {
    if !DELETE_KEYS.contains(&event.keystroke.key.as_str()) {
        return;
    }
    state.update(cx, |state, _| state.delete_selection());
}
