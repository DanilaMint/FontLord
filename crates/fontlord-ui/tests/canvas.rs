//! Тесты холста рисования: работа мыши с инструментами.

use std::ops::Deref;

use gpui::prelude::*;
use gpui::{
    Context, Entity, IntoElement, Modifiers, MouseButton, Render, ScrollDelta, ScrollWheelEvent,
    TouchPhase, VisualTestContext, Window, div, point, px,
};

use fontlord_core::document::{ElementKind, Project};
use fontlord_core::geometry::Point;
use fontlord_core::metrics::GuidelineKind;
use fontlord_core::tools::Tool;

use fontlord_ui::canvas_view::tools_logic::ViewTransform;
use fontlord_ui::state::AppState;

/// Корневой вид теста: холст во всё окно.
struct TestCanvasView {
    /// Состояние приложения.
    state: Entity<AppState>,
}

impl Render for TestCanvasView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(fontlord_ui::canvas_view::render_canvas(
                &self.state,
                window,
                cx,
            ))
    }
}

/// Создаёт окно с холстом и рисует его первый раз.
fn open_canvas(cx: &mut gpui::TestAppContext) -> (Entity<AppState>, VisualTestContext) {
    let state = cx.new(|_| AppState::new());
    let view_state = state.clone();
    let window = cx.add_window(move |_window, _cx| TestCanvasView {
        state: view_state.clone(),
    });
    let mut visual = VisualTestContext::from_window(*window.deref(), cx);
    // Первая отрисовка создаёт область холста, по которой ищутся попадания мыши.
    visual.update(|window, cx| {
        let _ = window.draw(cx);
    });
    (state, visual)
}

/// Преобразование экрана в единицы шрифта по фактическим границам холста.
fn transform(state: &Entity<AppState>, visual: &VisualTestContext) -> ViewTransform {
    let (origin, width, height) =
        fontlord_ui::canvas_view::canvas_bounds().expect("холст нарисован, границы известны");
    let app = visual.cx.app.borrow();
    let state = state.read(&app);
    ViewTransform::new(state.zoom, state.pan, origin, width, height)
}

/// Экранная позиция для точки в единицах шрифта.
fn screen_of(transform: &ViewTransform, font: Point) -> gpui::Point<gpui::Pixels> {
    let screen = transform.to_screen(font);
    point(px(screen.x), px(screen.y))
}

/// Устанавливает активный инструмент.
fn set_tool(state: &Entity<AppState>, tool: Tool, visual: &mut VisualTestContext) {
    visual.update(|_, cx| {
        state.update(cx, |state, _| state.set_tool(tool));
    });
}

/// Росчерк кисти создаёт ровно один элемент с одним замкнутым контуром.
#[gpui::test]
fn brush_stroke_creates_single_closed_element(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    set_tool(&state, Tool::Brush, &mut visual);
    let transform = transform(&state, &visual);

    let start = screen_of(&transform, Point::new(100.0, 200.0));
    let middle = screen_of(&transform, Point::new(200.0, 280.0));
    let end = screen_of(&transform, Point::new(300.0, 200.0));

    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(middle, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());

    let app = visual.cx.app.borrow();
    let glyph = state.read(&app).current_glyph().expect("глиф есть").clone();
    assert_eq!(glyph.elements.len(), 1, "росчерк создаёт один элемент");
    let element = &glyph.elements[0];
    assert_eq!(element.kind, ElementKind::Brush);
    assert_eq!(element.path.contours.len(), 1);
    assert!(element.path.contours[0].closed, "контур росчерка замкнут");
}

/// Клик по элементу выделяет его.
#[gpui::test]
fn click_on_element_selects_it(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    set_tool(&state, Tool::Brush, &mut visual);
    let transform = transform(&state, &visual);

    let start = screen_of(&transform, Point::new(100.0, 200.0));
    let end = screen_of(&transform, Point::new(300.0, 200.0));
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());

    set_tool(&state, Tool::Selection, &mut visual);
    let click = screen_of(&transform, Point::new(200.0, 200.0));
    visual.simulate_mouse_down(click, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(click, MouseButton::Left, Modifiers::default());

    let app = visual.cx.app.borrow();
    let state = state.read(&app);
    assert_eq!(state.selection.len(), 1, "элемент выделен");
}

/// Примитив «круг» создаёт элемент глифа.
#[gpui::test]
fn circle_primitive_creates_element(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    set_tool(&state, Tool::Circle, &mut visual);
    let transform = transform(&state, &visual);

    let start = screen_of(&transform, Point::new(200.0, 200.0));
    let end = screen_of(&transform, Point::new(400.0, 400.0));
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());

    let app = visual.cx.app.borrow();
    let glyph = state.read(&app).current_glyph().expect("глиф есть").clone();
    assert_eq!(glyph.elements.len(), 1, "круг добавлен в глиф");
    assert_eq!(glyph.elements[0].kind, ElementKind::Shape);
    assert_eq!(glyph.elements[0].path.contours.len(), 1);
    assert!(glyph.elements[0].path.contours[0].closed);
}

/// Ластик удаляет элемент, по которому попал.
#[gpui::test]
fn eraser_removes_hit_element(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    set_tool(&state, Tool::Brush, &mut visual);
    let transform = transform(&state, &visual);

    let start = screen_of(&transform, Point::new(100.0, 200.0));
    let end = screen_of(&transform, Point::new(300.0, 200.0));
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());

    set_tool(&state, Tool::Eraser, &mut visual);
    let click = screen_of(&transform, Point::new(200.0, 200.0));
    visual.simulate_mouse_down(click, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(click, MouseButton::Left, Modifiers::default());

    let app = visual.cx.app.borrow();
    let glyph = state.read(&app).current_glyph().expect("глиф есть").clone();
    assert!(glyph.elements.is_empty(), "элемент удалён ластиком");
}

/// Ctrl+колесо мыши меняет масштаб холста.
#[gpui::test]
fn ctrl_wheel_changes_zoom(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    let zoom_before = state.read(&visual.cx.app.borrow()).zoom;

    let modifiers = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    visual.simulate_event(ScrollWheelEvent {
        position: point(px(100.0), px(100.0)),
        delta: ScrollDelta::Lines(point(0.0, 1.0)),
        modifiers,
        touch_phase: TouchPhase::Moved,
    });

    let zoom_after = state.read(&visual.cx.app.borrow()).zoom;
    assert!(zoom_after > zoom_before, "масштаб увеличился");
}

/// Перетаскивание средней кнопкой мыши сдвигает вид холста.
#[gpui::test]
fn middle_button_drag_pans_canvas(cx: &mut gpui::TestAppContext) {
    let (state, mut visual) = open_canvas(cx);
    let pan_before = state.read(&visual.cx.app.borrow()).pan;

    let start = point(px(200.0), px(200.0));
    let end = point(px(300.0), px(200.0));
    visual.simulate_mouse_down(start, MouseButton::Middle, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Middle, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Middle, Modifiers::default());

    let pan_after = state.read(&visual.cx.app.borrow()).pan;
    assert!(
        (pan_after.x - pan_before.x).abs() > f32::EPSILON,
        "вид холста сдвинулся"
    );
}

/// Направляющие линии: пять линий при включённых и пустой список при выключенных.
#[test]
fn guidelines_for_returns_five_lines_when_enabled() {
    let project = Project::default();

    let guidelines = fontlord_ui::canvas_view::guidelines_for(&project, true);
    assert_eq!(guidelines.len(), 5, "пять направляющих линий");

    let baseline = guidelines
        .iter()
        .find(|line| line.kind == GuidelineKind::Baseline)
        .expect("базовая линия есть");
    assert_eq!(baseline.y, 0.0, "базовая линия проходит по нулю");

    let hidden = fontlord_ui::canvas_view::guidelines_for(&project, false);
    assert!(
        hidden.is_empty(),
        "выключенные направляющие не показываются"
    );
}
