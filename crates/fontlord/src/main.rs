//! Точка входа FontLord: инициализация приложения и открытие главного окна.

use gpui::px;
use gpui::{App, AppContext, Application, Bounds, WindowBounds, WindowOptions, size};

use fontlord_ui::app::RootView;
use fontlord_ui::state::AppState;

/// Размер окна при запуске.
const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 800.0;

fn main() {
    // Отладочный журнал включается переменной окружения FONTLORD_LOG.
    fontlord_ui::logging::init();
    // Источник ресурсов нужен, чтобы gpui отдавал SVG-иконки интерфейса.
    let application = Application::new().with_assets(fontlord_ui::panels::icons::FileAssetSource);
    application.run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };

        // Ошибка открытия окна — единственный фатальный случай: без окна
        // приложение бессмысленно, поэтому завершаемся с понятным сообщением.
        if let Err(error) = cx.open_window(options, |window, cx| {
            let state = cx.new(|_| AppState::new());
            let view = cx.new(|cx| RootView::new(state, cx));
            // Фокус на корневом элементе: иначе горячие клавиши не доставляются.
            let focus = view.read(cx).focus.clone();
            window.focus(&focus);
            view
        }) {
            eprintln!("FontLord: не удалось открыть окно: {error}");
            std::process::exit(1);
        }

        cx.activate(true);
    });
}
