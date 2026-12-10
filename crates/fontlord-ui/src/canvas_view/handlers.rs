//! Обработка событий мыши на холсте: рисование, выделение, перемещение, зум.

use gpui::{
    App, Entity, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ScrollDelta, ScrollWheelEvent, Window,
};

use fontlord_core::document::{ElementId, ElementKind};
use fontlord_core::editing::selection;
use fontlord_core::geometry::{Path, Point};
use fontlord_core::tools::Tool;
use fontlord_core::tools::hittest::hit_test_element;

use crate::state::AppState;

use super::session::{self, CanvasAction, TransformOrigin};
use super::tools_logic::{self, HIT_TOLERANCE, TransformFrame, ViewTransform};

/// Экранная точка мыши в единицах шрифта.
pub(super) fn font_point(
    state: &Entity<AppState>,
    screen: Point,
    window: &mut Window,
    cx: &mut App,
) -> Point {
    view_transform(state, window, cx).to_font(screen)
}

/// Преобразование вида холста по текущему состоянию.
pub(super) fn view_transform(
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> ViewTransform {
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
    ViewTransform::new(state.zoom, state.pan, origin, width, height)
}

/// Рамка трансформации текущего выделения.
pub(super) fn transform_frame(
    state: &Entity<AppState>,
    transform: &ViewTransform,
    cx: &mut App,
) -> Option<TransformFrame> {
    let state = state.read(cx);
    let glyph = state.current_glyph()?;
    tools_logic::transform_frame(glyph, state.selection.ids(), transform)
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
    crate::log_debug!(
        "нажатие кнопки {:?} на холсте: экран=({:.0}, {:.0}) шрифт=({:.1}, {:.1}) инструмент={:?}",
        event.button,
        screen.x,
        screen.y,
        point.x,
        point.y,
        state.read(cx).tool.active
    );

    match event.button {
        MouseButton::Middle => {
            session::with_session(|session| session.action = CanvasAction::Pan { last: point });
        }
        MouseButton::Left => {
            handle_left_down(state, screen, point, event.modifiers.shift, window, cx)
        }
        MouseButton::Right => handle_right_down(state, screen, window, cx),
        _ => {}
    }
    // Холст перерисовывается, чтобы показать «резиковую» фигуру и новый вид.
    cx.notify(state.entity_id());
}

/// Нажатие правой кнопки мыши — отдаление инструментом «Масштаб».
fn handle_right_down(state: &Entity<AppState>, screen: Point, window: &mut Window, cx: &mut App) {
    if state.read(cx).tool.active != Tool::Zoom {
        return;
    }
    zoom_at(state, screen, 1.0 / tools_logic::ZOOM_STEP, window, cx);
}

/// Нажатие левой кнопки мыши — начало работы инструмента.
fn handle_left_down(
    state: &Entity<AppState>,
    screen: Point,
    point: Point,
    shift: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let tool = state.read(cx).tool.active;
    match tool {
        Tool::Brush => {
            state.update(cx, |state, _| {
                state.brush_points.clear();
                state.brush_points.push(point);
            });
        }
        Tool::Eraser => erase_at(state, point, cx),
        Tool::Cursor => cursor_left_down(state, point, shift, cx),
        Tool::Bezier => start_node_drag(state, point, cx),
        Tool::Zoom => zoom_at(state, screen, tools_logic::ZOOM_STEP, window, cx),
        Tool::Transform => transform_left_down(state, screen, point, window, cx),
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

/// Инструмент «Курсор»: по элементу — выделение и перетаскивание, по пустому
/// месту — «резиковая» рамка.
fn cursor_left_down(state: &Entity<AppState>, point: Point, shift: bool, cx: &mut App) {
    let hit = state
        .read(cx)
        .current_glyph()
        .and_then(|glyph| tools_logic::hit_element_at(&glyph.elements, point, HIT_TOLERANCE));
    match hit {
        Some(id) => {
            state.update(cx, |state, _| {
                if shift {
                    state.selection.toggle(id);
                } else {
                    state.selection.select_only(id);
                }
            });
            // Снимок в историю пишется один раз на всё перетаскивание.
            state.update(cx, |state, _| state.begin_edit());
            session::with_session(|session| {
                session.action = CanvasAction::MoveSelection { last: point };
            });
        }
        None => {
            session::with_session(|session| {
                session.action = CanvasAction::RubberBand {
                    from: point,
                    to: point,
                };
            });
        }
    }
}

/// Инструмент «Трансформация»: маркер рамки — масштабирование, кольцо вокруг
/// рамки — поворот.
fn transform_left_down(
    state: &Entity<AppState>,
    screen: Point,
    point: Point,
    window: &mut Window,
    cx: &mut App,
) {
    let transform = view_transform(state, window, cx);
    let Some(frame) = transform_frame(state, &transform, cx) else {
        return;
    };

    if let Some(handle) =
        tools_logic::hit_transform_handles(&frame.handles, screen, tools_logic::HANDLE_RADIUS)
    {
        let Some(original) = transform_origin(state, cx) else {
            return;
        };
        let origin = tools_logic::handle_positions(frame.bounds)
            .into_iter()
            .find(|(candidate, _)| *candidate == handle)
            .map(|(_, position)| position)
            .unwrap_or(point);
        let anchor = tools_logic::handle_anchor(frame.bounds, handle);
        push_gesture_history(state, cx);
        session::with_session(|session| {
            session.action = CanvasAction::TransformScale {
                handle,
                anchor,
                origin,
                original,
            };
        });
        return;
    }

    if tools_logic::near_frame_edge(frame.rect, screen, tools_logic::ROTATE_RING) {
        let Some(original) = transform_origin(state, cx) else {
            return;
        };
        let center = frame.bounds.center();
        push_gesture_history(state, cx);
        session::with_session(|session| {
            session.action = CanvasAction::TransformRotate {
                center,
                original,
                start_angle: tools_logic::cursor_angle(center, point),
            };
        });
        return;
    }

    // Вне рамки выделение можно перетащить целиком.
    state.update(cx, |state, _| state.begin_edit());
    session::with_session(|session| {
        session.action = CanvasAction::MoveSelection { last: point };
    });
}

/// Снимок выделенных элементов перед трансформацией.
fn transform_origin(state: &Entity<AppState>, cx: &mut App) -> Option<TransformOrigin> {
    let state = state.read(cx);
    let glyph = state.current_glyph()?;
    let paths: Vec<(ElementId, Path)> = glyph
        .elements
        .iter()
        .filter(|element| state.selection.contains(element.id))
        .map(|element| (element.id, element.path.clone()))
        .collect();
    if paths.is_empty() {
        return None;
    }
    Some(TransformOrigin { paths })
}

/// Движение мыши: рисование, перемещение, панорамирование.
pub(super) fn handle_mouse_move(
    state: &Entity<AppState>,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let screen = Point::new(f32::from(event.position.x), f32::from(event.position.y));
    session::set_last_mouse(screen);
    let point = font_point(state, screen, window, cx);
    let action = session::with_session(|session| session.action.clone());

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
            state.update(cx, |state, _| state.move_selection_quietly(delta));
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
        CanvasAction::RubberBand { from, .. } => {
            session::with_session(|session| {
                session.action = CanvasAction::RubberBand { from, to: point };
            });
        }
        CanvasAction::TransformScale {
            handle,
            anchor,
            origin,
            original,
        } => {
            if pressed != Some(MouseButton::Left) {
                return;
            }
            let ratios = tools_logic::scale_ratios(handle, anchor, origin, point);
            apply_scale(state, &original, anchor, ratios, event.modifiers.shift, cx);
        }
        CanvasAction::TransformRotate {
            center,
            original,
            start_angle,
        } => {
            if pressed != Some(MouseButton::Left) {
                return;
            }
            let mut angle = tools_logic::cursor_angle(center, point) - start_angle;
            if event.modifiers.shift {
                angle = tools_logic::snap_angle(angle, tools_logic::ROTATE_STEP_DEG);
            }
            apply_rotation(state, &original, center, angle, cx);
        }
        CanvasAction::Idle => continue_with_tool(state, event, point, cx),
    }
    // Холст перерисовывается, чтобы показать «резиковую» фигуру и новый вид.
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
            // Периодически пишем статистику ввода: она показывает, с какой
            // плотностью приходят точки мыши.
            let count = state.read(cx).brush_points.len();
            if count.is_multiple_of(5) {
                let points = state.read(cx).brush_points.clone();
                let step = super::tools_logic::input_step(&points);
                crate::log_debug!("ввод кисти: точек={count} шаг={step:.3} ед. шрифта");
            }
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
    let action = session::with_session(|session| session.action.clone());
    let tool = state.read(cx).tool.active;

    match action {
        CanvasAction::Draw { from, to } => {
            let width = state.read(cx).tool.brush.width;
            if let Some(path) = tools_logic::shape_for(tool, from, to, width) {
                state.update(cx, |state, _| state.add_element(ElementKind::Shape, path));
            }
        }
        CanvasAction::Idle if tool == Tool::Brush => finish_stroke(state, cx),
        CanvasAction::RubberBand { from, to } => {
            select_in_band(state, from, to, event.modifiers.shift, cx)
        }
        CanvasAction::MoveSelection { .. } | CanvasAction::MoveNode { .. } => {
            // Итоговое состояние перетаскивания попадает в историю один раз.
            state.update(cx, |state, _| state.end_edit());
        }
        _ => {}
    }
    session::reset_action();
    // Холст перерисовывается после завершения работы инструмента.
    cx.notify(state.entity_id());
}

/// Выделение элементов «резиковой» рамкой.
fn select_in_band(state: &Entity<AppState>, from: Point, to: Point, shift: bool, cx: &mut App) {
    let rect = tools_logic::rect_from_points(from, to);
    let Some(ids) = state
        .read(cx)
        .current_glyph()
        .map(|glyph| selection::select_in_rect(glyph, rect))
    else {
        return;
    };
    state.update(cx, |state, _| {
        if !shift {
            state.selection.clear();
        }
        for id in ids {
            state.selection.add(id);
        }
    });
}

/// Завершение росчерка кисти: строим контур и добавляем элемент в глиф.
fn finish_stroke(state: &Entity<AppState>, cx: &mut App) {
    let (points, width, smoothing, optimization, pixel_size) = {
        let state = state.read(cx);
        (
            state.brush_points.clone(),
            state.tool.brush.width,
            state.tool.brush.smoothing,
            state.optimization,
            tools_logic::pixel_size(state.zoom),
        )
    };
    let path = tools_logic::stroke_to_path(&points, width, smoothing, optimization, pixel_size);
    state.update(cx, |state, _| {
        state.brush_points.clear();
        state.add_element(ElementKind::Brush, path);
    });
}

/// Приближение или отдаление холста относительно точки курсора.
fn zoom_at(
    state: &Entity<AppState>,
    screen: Point,
    factor: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let zoomed = {
        let transform = view_transform(state, window, cx);
        transform.zoomed_at(screen, factor)
    };
    state.update(cx, |state, _| {
        state.zoom = zoomed.zoom;
        state.pan = zoomed.pan;
    });
}

/// Масштабирование выделения маркером рамки.
///
/// Без Shift оси масштабируются независимо, с Shift — пропорционально, по
/// большей из осей. Результат всегда считается от исходного состояния, поэтому
/// смена режима посреди перетаскивания не искажает форму.
fn apply_scale(
    state: &Entity<AppState>,
    original: &TransformOrigin,
    anchor: Point,
    ratios: Point,
    shift: bool,
    cx: &mut App,
) {
    let (factor_x, factor_y) = if shift {
        let factor = tools_logic::proportional_ratio(ratios);
        (factor, factor)
    } else {
        (ratios.x, ratios.y)
    };
    if (factor_x - 1.0).abs() < f32::EPSILON && (factor_y - 1.0).abs() < f32::EPSILON {
        return;
    }
    state.update(cx, |app_state, _| {
        restore_original(app_state, original);
        let codepoint = app_state.current_glyph;
        let glyph = app_state.project.glyph_mut_or_create(codepoint);
        for element in &mut glyph.elements {
            if let Some((_, path)) = original.paths.iter().find(|(id, _)| *id == element.id) {
                element.path = path.clone();
                tools_logic::scale_path_about_axes(&mut element.path, anchor, factor_x, factor_y);
            }
        }
        app_state.content_revision += 1;
    });
}

/// Поворот выделения вокруг центра рамки.
fn apply_rotation(
    state: &Entity<AppState>,
    original: &TransformOrigin,
    center: Point,
    angle: f32,
    cx: &mut App,
) {
    if angle.abs() < f32::EPSILON {
        return;
    }
    state.update(cx, |app_state, _| {
        restore_original(app_state, original);
        let codepoint = app_state.current_glyph;
        let glyph = app_state.project.glyph_mut_or_create(codepoint);
        let ids: Vec<ElementId> = original.paths.iter().map(|(id, _)| *id).collect();
        selection::rotate_elements(glyph, &ids, center, angle);
        app_state.content_revision += 1;
    });
}

/// Возвращает выделенные элементы к состоянию до трансформации.
fn restore_original(app_state: &mut AppState, original: &TransformOrigin) {
    let codepoint = app_state.current_glyph;
    let glyph = app_state.project.glyph_mut_or_create(codepoint);
    for element in &mut glyph.elements {
        if let Some((_, path)) = original.paths.iter().find(|(id, _)| *id == element.id) {
            element.path = path.clone();
        }
    }
}

/// Запись состояния глифа в историю перед началом жеста трансформации.
///
/// Внутри жеста история не пополняется: один жест — одна запись.
fn push_gesture_history(state: &Entity<AppState>, cx: &mut App) {
    state.update(cx, |app_state, _| {
        if let Some(before) = app_state.current_glyph().cloned() {
            app_state.push_history(&before);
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
        // Снимок в историю пишется один раз на всё перетаскивание.
        state.update(cx, |state, _| state.begin_edit());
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
///
/// Снимок в историю не пишется: он уже сделан при начале перетаскивания.
fn move_node(
    state: &Entity<AppState>,
    element: ElementId,
    contour: usize,
    node: usize,
    delta: Point,
    cx: &mut App,
) {
    state.update(cx, |app_state, _| {
        app_state.note_edit_changed();
        let codepoint = app_state.current_glyph;
        let glyph = app_state.project.glyph_mut_or_create(codepoint);
        if let Some(item) = glyph.elements.iter_mut().find(|item| item.id == element) {
            tools_logic::move_node(&mut item.path, contour, node, delta);
        }
        app_state.content_revision += 1;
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
    let transform = view_transform(state, window, cx);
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
