//! Headless-тесты меню и дока.

use fontlord_core::document::ElementKind;
use fontlord_core::geometry::Point;
use fontlord_core::tools::shapes::rectangle;
use fontlord_ui::app::RootView;
use fontlord_ui::dock::{DockLayout, DockRegion, PanelId};
use fontlord_ui::menu::{MenuAction, MenuId, ToolId};
use fontlord_ui::state::AppState;
use gpui::{AppContext, TestAppContext, VisualTestContext, px};

/// Создаёт окно с корневым видом и headless-контекстом.
fn open_window(cx: &mut TestAppContext) -> (gpui::Entity<RootView>, &mut VisualTestContext) {
    cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        RootView::new(fontlord_core::document::Language::English, state, cx)
    })
}

#[gpui::test]
fn clicking_menu_title_opens_dropdown(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let bounds = visual
        .debug_bounds("menu-File")
        .expect("заголовок меню «Файл» отрисован");
    let position = bounds.center();
    visual.simulate_click(position, gpui::Modifiers::default());

    view.read_with(cx, |view: &RootView, _| {
        assert_eq!(view.open_menu(), Some(MenuId::File));
    });
}

#[gpui::test]
fn dropdown_is_rendered_below_the_menu_bar(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let bounds = visual
        .debug_bounds("menu-File")
        .expect("заголовок меню «Файл» отрисован");
    visual.simulate_click(bounds.center(), gpui::Modifiers::default());
    visual.run_until_parked();

    let layer = visual
        .debug_bounds("menu-layer")
        .expect("слой выпадающего списка отрисован");
    assert!(
        layer.top() >= bounds.bottom() - px(4.0),
        "список должен открываться под строкой меню: {layer:?} против {bounds:?}"
    );
    assert!(
        f32::from(layer.size.height) > 20.0,
        "список должен быть ненулевой высоты"
    );

    view.read_with(cx, |view: &RootView, _| {
        assert_eq!(view.open_menu(), Some(MenuId::File));
    });
}

#[gpui::test]
fn undo_command_reverts_last_change(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let state = view.read_with(cx, |view: &RootView, _| view.state.clone());
    state.update(cx, |state, _| {
        state.add_element(
            ElementKind::Brush,
            rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
        );
    });
    let elements = state
        .read_with(cx, |state: &AppState, _| {
            state.current_glyph().map(|glyph| glyph.elements.len())
        })
        .expect("глиф");
    assert_eq!(elements, 1);

    view.update(cx, |view, cx| {
        view.apply_action(MenuAction::Undo, cx);
    });

    let elements = state
        .read_with(cx, |state: &AppState, _| {
            state.current_glyph().map(|glyph| glyph.elements.len())
        })
        .expect("глиф");
    assert_eq!(elements, 0);
}

#[gpui::test]
fn select_all_command_selects_every_element(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let state = view.read_with(cx, |view: &RootView, _| view.state.clone());
    state.update(cx, |state, _| {
        state.add_element(
            ElementKind::Brush,
            rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
        );
    });

    view.update(cx, |view, cx| {
        view.apply_action(MenuAction::SelectAll, cx);
    });

    let selected = state.read_with(cx, |state: &AppState, _| state.selection.len());
    assert_eq!(selected, 1);
}

#[gpui::test]
fn tool_command_switches_active_tool(cx: &mut TestAppContext) {
    let (view, visual) = open_window(cx);
    visual.run_until_parked();

    let state = view.read_with(cx, |view: &RootView, _| view.state.clone());
    view.update(cx, |view, cx| {
        view.apply_action(MenuAction::SetTool(ToolId::Eraser), cx);
    });

    let tool = state.read_with(cx, |state: &AppState, _| state.tool.active);
    assert_eq!(tool, fontlord_core::tools::Tool::Eraser);
}

#[gpui::test]
fn panels_can_be_moved_between_regions() {
    let mut layout = DockLayout::default();
    assert!(layout.center.contains(&PanelId::Drawing));

    layout.move_panel(PanelId::Preview, DockRegion::Center);
    assert!(layout.center.contains(&PanelId::Preview));
    assert!(!layout.right.contains(&PanelId::Preview));
}
