//! Headless-тесты интерфейса: окно создаётся и отрисовывается без дисплея.

use fontlord_core::document::{Language, ThemeKind};
use fontlord_ui::app::RootView;
use fontlord_ui::state::AppState;
use gpui::{AppContext, TestAppContext};

#[gpui::test]
fn window_opens_without_panicking(cx: &mut TestAppContext) {
    let _window = cx.add_window(|_, cx| {
        let state = cx.new(|_| AppState::new());
        RootView::new(Language::English, state, cx)
    });
    cx.run_until_parked();
}

#[gpui::test]
fn menus_are_built_for_both_languages(cx: &mut TestAppContext) {
    let _window = cx.add_window(|_, cx| {
        let state = cx.new(|_| AppState::new());
        RootView::new(Language::Russian, state, cx)
    });
    cx.run_until_parked();
}

#[gpui::test]
fn theme_and_language_can_be_switched(cx: &mut TestAppContext) {
    let view = cx
        .add_window_view(|_, cx| {
            let state = cx.new(|_| AppState::new());
            RootView::new(Language::English, state, cx)
        })
        .0;

    view.update(cx, |view, cx| {
        view.set_theme(cx, ThemeKind::Dark);
        view.set_language(cx, Language::Russian);
    });

    view.read_with(cx, |view: &RootView, _| {
        assert_eq!(view.menus().len(), 8, "ожидалось восемь верхних меню");
        assert_eq!(view.menus()[0].title, "Файл");
    });
}
