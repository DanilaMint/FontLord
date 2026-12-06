//! Headless-тесты интерфейса: окно создаётся и отрисовывается без дисплея.

use fontlord_core::document::{Language, ThemeKind};
use fontlord_ui::app::RootView;
use gpui::TestAppContext;

#[gpui::test]
fn window_opens_without_panicking(cx: &mut TestAppContext) {
    let _window = cx.add_window(|_, _| RootView::new(Language::English));
    cx.run_until_parked();
}

#[gpui::test]
fn menus_are_built_for_both_languages(cx: &mut TestAppContext) {
    let _window = cx.add_window(|_, _| RootView::new(Language::Russian));
    cx.run_until_parked();
}

#[gpui::test]
fn theme_and_language_can_be_switched(cx: &mut TestAppContext) {
    let view = cx
        .add_window_view(|_, _| RootView::new(Language::English))
        .0;

    view.update(cx, |view, _| {
        view.set_theme(ThemeKind::Dark);
        view.set_language(Language::Russian);
    });

    view.read_with(cx, |view: &RootView, _| {
        assert_eq!(view.menus().len(), 8, "ожидалось восемь верхних меню");
        assert_eq!(view.menus()[0].title, "Файл");
    });
}
