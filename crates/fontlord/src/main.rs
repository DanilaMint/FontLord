//! Точка входа FontLord: инициализация приложения и открытие главного окна.

use gpui::px;
use gpui::{App, AppContext, Application, Bounds, WindowBounds, WindowOptions, size};

use fontlord_core::document::Language;
use fontlord_ui::app::RootView;
use fontlord_ui::state::AppState;

/// Размер окна при запуске.
const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 800.0;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };

        // Ошибка открытия окна — единственный фатальный случай: без окна
        // приложение бессмысленно, поэтому завершаемся с понятным сообщением.
        if let Err(error) = cx.open_window(options, |_, cx| {
            let state = cx.new(|_| AppState::new());
            cx.new(|_| RootView::new(Language::English, state))
        }) {
            eprintln!("FontLord: не удалось открыть окно: {error}");
            std::process::exit(1);
        }

        cx.activate(true);
    });
}
