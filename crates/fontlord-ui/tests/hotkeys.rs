//! Тесты горячих клавиш окна.

use std::ops::Deref;

use fontlord_core::document::{ElementKind, Language};
use fontlord_core::geometry::Point;
use fontlord_core::tools::Tool;
use fontlord_core::tools::shapes::rectangle;
use fontlord_ui::app::RootView;
use fontlord_ui::state::AppState;
use gpui::prelude::*;
use gpui::{
    AppContext, Context, Entity, FocusHandle, IntoElement, Render, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

/// Создаёт окно с корневым видом и headless-контекстом.
fn open_window(cx: &mut TestAppContext) -> (gpui::Entity<RootView>, &mut VisualTestContext) {
    cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        RootView::new(Language::English, state, cx)
    })
}

/// Переводит фокус окна на корневой элемент и вводит сочетание клавиш.
fn press(visual: &mut VisualTestContext, focus: &FocusHandle, keys: &str) {
    visual.update(|window, _| window.focus(focus));
    visual.simulate_keystrokes(keys);
}

#[gpui::test]
fn alt_p_switches_active_tool_to_brush(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let (focus, state) = visual.update(|_, cx| {
        let focus = view.read_with(cx, |view: &RootView, _| view.focus.clone());
        let state = view.read_with(cx, |view: &RootView, _| view.state.clone());
        // Начинаем с другого инструмента, чтобы смена была заметна.
        state.update(cx, |state, _| state.set_tool(Tool::Eraser));
        (focus, state)
    });

    press(visual, &focus, "alt-p");

    let tool = visual.update(|_, cx| state.read_with(cx, |state: &AppState, _| state.tool.active));
    assert_eq!(tool, Tool::Brush);
}

#[gpui::test]
fn ctrl_z_undoes_last_change(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let (focus, state) = visual.update(|_, cx| {
        let focus = view.read_with(cx, |view: &RootView, _| view.focus.clone());
        let state = view.read_with(cx, |view: &RootView, _| view.state.clone());
        state.update(cx, |state, _| {
            state.add_element(
                ElementKind::Brush,
                rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
            );
        });
        (focus, state)
    });

    press(visual, &focus, "ctrl-z");

    let elements = visual.update(|_, cx| {
        state.read_with(cx, |state: &AppState, _| {
            state.current_glyph().map(|glyph| glyph.elements.len())
        })
    });
    assert_eq!(elements, Some(0));
}

/// Корневой вид теста: холст во всё окно.
struct CanvasView {
    /// Состояние приложения.
    state: Entity<AppState>,
}

impl Render for CanvasView {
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

/// Клик по холсту даёт ему фокус, и Delete удаляет выделенный элемент.
#[gpui::test]
fn delete_removes_selection_after_click_on_canvas(cx: &mut TestAppContext) {
    let state = cx.new(|_| AppState::new());
    let view_state = state.clone();
    let window = cx.add_window(move |_window, _cx| CanvasView {
        state: view_state.clone(),
    });
    let mut visual = VisualTestContext::from_window(*window.deref(), cx);
    visual.update(|window, cx| {
        let _ = window.draw(cx);
    });

    visual.update(|_, cx| {
        state.update(cx, |state, _| {
            state.add_element(
                ElementKind::Brush,
                rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
            );
            state.select_all();
        });
    });

    // Клик по холсту переводит фокус на него.
    visual.simulate_mouse_down(
        point(px(100.0), px(100.0)),
        gpui::MouseButton::Left,
        gpui::Modifiers::default(),
    );
    visual.simulate_keystrokes("delete");

    let elements = visual.update(|_, cx| {
        state.read_with(cx, |state: &AppState, _| {
            state.current_glyph().map(|glyph| glyph.elements.len())
        })
    });
    assert_eq!(elements, Some(0), "Delete удалил выделенный элемент");
}
