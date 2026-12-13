//! Корневой вид приложения: меню-бар, док из трёх областей и статус-бар.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, CursorStyle, DefiniteLength, Entity, FocusHandle, InteractiveElement,
    IntoElement, Length, MouseButton, Render, SharedString, Window, div, px,
};

use fluent_bundle::FluentArgs;
use fontlord_core::document::{Language, ThemeKind};
use fontlord_core::geometry::Point;
use fontlord_core::tools::OptimizationMode;

use crate::canvas_view::tools_logic::ViewTransform;
use crate::commands::{self, CommandOutcome};
use crate::dock::{DockLayout, DockRegion, PanelId};
use crate::l10n::Localizer;
use crate::menu::{
    MENU_DROPDOWN_WIDTH, Menu, MenuAction, MenuId, MenuSelectHandler, SUBMENU_WIDTH,
    SubmenuHoverHandler, ToolId, build_menus, render_dropdown, render_submenu,
};
use crate::settings::AppSettings;
use crate::state::AppState;
use crate::theme::Theme;

/// Высота полосы меню в пикселях.
const MENU_BAR_HEIGHT: f32 = 32.0;
/// Высота полосы состояния в пикселях.
const STATUS_BAR_HEIGHT: f32 = 28.0;
/// Примерная высота строки меню в пикселях.
const MENU_ITEM_HEIGHT: f32 = 26.0;
/// Отступ между списком меню и его содержимым по вертикали.
const MENU_LIST_PADDING: f32 = 4.0;
/// Запас при проверке попадания клика в выпадающий список.
const MENU_HIT_TOLERANCE: f32 = 140.0;

/// Ширина разделителя дока в пикселях.
const SPLITTER_WIDTH: f32 = 4.0;
/// Внутренний отступ панели дока в пикселях.
const PANEL_PADDING: f32 = 8.0;
/// Примерная высота заголовка панели в пикселях.
const PANEL_HEADER_HEIGHT: f32 = 22.0;
/// Примерная высота полосы вкладок глифов в пикселях.
const TAB_BAR_HEIGHT: f32 = 30.0;

/// Порог перетаскивания заголовка панели по вертикали (в пикселях).
const PANEL_DRAG_THRESHOLD: f32 = 40.0;

/// Шаг приближения холста.
const ZOOM_STEP: f32 = 1.2;

/// Задержка сохранения настроек после изменения (в миллисекундах).
const SETTINGS_SAVE_DELAY: Duration = Duration::from_millis(500);

/// Период мигания курсора в текстовом поле.
const CARET_BLINK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// Минимальная ширина области дока в долях окна.
const MIN_REGION_RATIO: f32 = 0.12;
/// Максимальная ширина области дока в долях окна.
const MAX_REGION_RATIO: f32 = 0.6;

/// Корневой вид главного окна.
pub struct RootView {
    /// Состояние приложения (проект, инструмент, выделение).
    pub state: Entity<AppState>,
    localizer: Localizer,
    layout: DockLayout,
    menus: Vec<Menu>,
    /// Меню, открытое по клику в текущий момент.
    pub open_menu: Option<MenuId>,
    /// Индекс открытого подменю в текущем открытом меню.
    open_submenu: Option<usize>,
    /// Какой разделитель дока сейчас перетаскивают.
    drag: Option<DragRegion>,
    /// Позиция открытого выпадающего списка по горизонтали (в окне).
    menu_anchor: Option<f32>,
    /// Фокус корневого элемента: на нём висят горячие клавиши всего окна.
    pub focus: FocusHandle,
    /// Мигает ли сейчас курсор в активном текстовом поле.
    caret_blink_running: bool,
    /// Настройки приложения: сохраняются между сессиями.
    settings: AppSettings,
    /// Счётчик изменений настроек: отложенное сохранение устарело, если счётчик изменился.
    settings_revision: Rc<Cell<u64>>,
    /// Перетаскивание заголовка панели по вертикали.
    panel_drag: Option<PanelDrag>,
    /// Размер окна (ширина, высота) в пикселях: нужен для расчёта зума холста.
    viewport: (f32, f32),
}

/// Разделитель дока, который перетаскивают.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragRegion {
    Left,
    Right,
}

/// Состояние перетаскивания заголовка панели по вертикали.
#[derive(Clone, Copy, Debug)]
struct PanelDrag {
    /// Панель, которую перетаскивают.
    panel: PanelId,
    /// Последняя позиция курсора по вертикали.
    last_y: f32,
    /// Накопленное смещение, ещё не превысившее порог.
    offset: f32,
}

impl RootView {
    /// Создаёт корневой вид: язык, тема, режим оптимизации и раскладка дока
    /// берутся из сохранённых настроек.
    ///
    /// `cx` нужен для создания дескриптора фокуса корневого элемента: без него
    /// окно не получает клавиатурный фокус и горячие клавиши не доставляются.
    pub fn new(state: Entity<AppState>, cx: &mut App) -> Self {
        let (settings, load_error) = match AppSettings::load() {
            Ok(settings) => (settings, None),
            Err(error) => (AppSettings::default(), Some(error)),
        };

        crate::log_debug!(
            "запуск: каталог настроек={:?} язык={:?} тема={:?} оптимизация={:?} ошибка={:?}",
            crate::settings::AppSettings::config_path(),
            settings.language,
            settings.theme,
            settings.optimization,
            load_error
        );
        let language = settings.language;
        let localizer = Localizer::new(language).unwrap_or_else(|_| {
            // Перевод не должен быть причиной падения: при ошибке берём английский.
            Localizer::new(Language::English).expect("английский перевод всегда доступен")
        });
        let menus = build_menus(&localizer);

        state.update(cx, |state, _| {
            state.language = language;
            state.theme = settings.theme;
            state.optimization = settings.optimization;
            if let Some(error) = load_error {
                // Настройки не прочитались: сообщаем и работаем со значениями по умолчанию.
                state.notify(error);
            }
        });

        Self {
            state,
            localizer,
            layout: settings.layout.clone(),
            menus,
            open_menu: None,
            open_submenu: None,
            drag: None,
            menu_anchor: None,
            focus: cx.focus_handle(),
            caret_blink_running: false,
            settings,
            settings_revision: Rc::new(Cell::new(0)),
            panel_drag: None,
            viewport: (1280.0, 800.0),
        }
    }

    /// Текущая тема оформления: единый источник — состояние приложения.
    pub fn theme(&self, cx: &App) -> Theme {
        Theme::new(self.state.read(cx).theme)
    }

    /// Раскладка дока.
    pub fn layout(&self) -> &DockLayout {
        &self.layout
    }

    /// Заменяет раскладку дока (используется при загрузке настроек и в тестах).
    pub fn set_layout(&mut self, layout: DockLayout) {
        self.layout = layout;
    }

    /// Меню приложения.
    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    /// Открытое в данный момент меню.
    pub fn open_menu(&self) -> Option<MenuId> {
        self.open_menu
    }

    /// Открытое подменю текущего меню (индекс подменю).
    pub fn open_submenu(&self) -> Option<usize> {
        self.open_submenu
    }

    /// Переключает язык интерфейса.
    pub fn set_language(&mut self, cx: &mut Context<Self>, language: Language) {
        let Ok(localizer) = Localizer::new(language) else {
            return;
        };
        self.menus = build_menus(&localizer);
        self.localizer = localizer;
        self.state.update(cx, |state, _| {
            state.language = language;
        });
        self.settings.language = language;
        self.schedule_settings_save(cx);
    }

    /// Переключает тему оформления.
    pub fn set_theme(&mut self, cx: &mut Context<Self>, kind: ThemeKind) {
        self.state.update(cx, |state, _| {
            state.theme = kind;
        });
        self.settings.theme = kind;
        self.schedule_settings_save(cx);
    }

    /// Переключает режим оптимизации росчерка кисти.
    pub fn set_optimization(&mut self, cx: &mut Context<Self>, mode: OptimizationMode) {
        self.state.update(cx, |state, _| {
            state.optimization = mode;
        });
        self.settings.optimization = mode;
        self.schedule_settings_save(cx);
    }

    /// Выполняет действие меню.
    pub fn apply_action(&mut self, action: MenuAction, cx: &mut Context<Self>) {
        match action {
            MenuAction::NewProject => {
                let fresh = cx.new(|_| AppState::new());
                self.state = fresh;
                self.layout = DockLayout::default();
                self.close_menu();
                self.sync_layout_settings(cx);
            }
            MenuAction::OpenProject => {
                if let Some(path) = commands::pick_open_path("flproj") {
                    match commands::load_project_from_file(&path, &self.localizer) {
                        Ok(project) => {
                            let loaded = cx.new(|_| AppState::new());
                            loaded.update(cx, |state, _| {
                                state.project = project;
                                state.project_path = Some(path);
                            });
                            self.state = loaded;
                            self.close_menu();
                        }
                        Err(message) => self.notify(cx, message),
                    }
                }
            }
            MenuAction::Save | MenuAction::SaveAs => {
                let name = self.state.read(cx).project.name.clone();
                let path = self
                    .state
                    .read(cx)
                    .project_path
                    .clone()
                    .filter(|_| matches!(action, MenuAction::Save))
                    .or_else(|| commands::pick_save_path(&format!("{name}.flproj"), "flproj"));
                if let Some(path) = path {
                    let project = self.state.read(cx).project.clone();
                    match commands::save_project_to_file(&project, &path, &self.localizer) {
                        Ok(()) => {
                            self.state.update(cx, |state, _| {
                                state.project_path = Some(path);
                            });
                            self.close_menu();
                        }
                        Err(message) => self.notify(cx, message),
                    }
                }
            }
            MenuAction::Close => {
                let fresh = cx.new(|_| AppState::new());
                self.state = fresh;
                self.close_menu();
            }
            MenuAction::Export(format) => self.export_single(format, cx),
            MenuAction::ExportAll => self.export_all(cx),
            MenuAction::Decompile(format) => self.decompile(format, cx),
            MenuAction::SetTheme(kind) => {
                self.set_theme(cx, kind);
                self.close_menu();
            }
            MenuAction::SetOptimization(mode) => {
                self.set_optimization(cx, mode);
                self.close_menu();
            }
            MenuAction::OpenDocs => {
                let url = "https://github.com/fontlord/fontlord";
                let mut args = FluentArgs::new();
                args.set("url", url);
                let message = self.localizer.t_with_args("notify-docs", &args);
                self.notify(cx, message);
            }
            MenuAction::About => {
                let version = env!("CARGO_PKG_VERSION");
                let mut args = FluentArgs::new();
                args.set("version", version);
                let message = self.localizer.t_with_args("about-version", &args);
                self.notify(cx, message);
            }
            MenuAction::License => {
                let message = self.localizer.t("license-summary");
                self.notify(cx, message);
            }
            other => {
                let outcome = commands::apply_local_command(&self.state, other, cx);
                if outcome == CommandOutcome::MenuNeedsRebuild {
                    let language = self.state.read(cx).language;
                    self.set_language(cx, language);
                }
                self.close_menu();
            }
        }
    }

    /// Экспортирует проект в один формат: сборка идёт в фоновом потоке.
    fn export_single(&mut self, format: crate::menu::ExportFormat, cx: &mut Context<Self>) {
        let name = self.state.read(cx).project.name.clone();
        let extension = format.extension();
        let Some(path) = commands::pick_save_path(&format!("{name}.{extension}"), extension) else {
            return;
        };
        let project = self.state.read(cx).project.clone();
        // Сборка одного шрифта — это компиляция, а не экспорт всех форматов.
        let label = self.localizer.t("status-compiling");
        self.run_background(
            cx,
            label,
            move || commands::export_to_file_plain(&project, format, &path),
            |view, result, cx| match result {
                Ok(()) => view.close_menu(),
                Err(error) => {
                    let message = view
                        .localizer
                        .t_with_args("error-export", &fluent_args(&[("error", error)]));
                    view.notify(cx, message);
                }
            },
        );
    }

    /// Экспортирует проект во все форматы: сборка идёт в фоновом потоке.
    fn export_all(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = commands::pick_folder() else {
            return;
        };
        let project = self.state.read(cx).project.clone();
        let label = self.localizer.t("status-exporting");
        self.run_background(
            cx,
            label,
            move || fontlord_format::export::export_project_all_to_dir(&project, &dir),
            |view, results, cx| {
                view.close_menu();
                let saved = results
                    .iter()
                    .filter(|result| result.error.is_none())
                    .count();
                let errors: Vec<String> = results
                    .iter()
                    .filter_map(|result| result.error.clone())
                    .collect();
                if errors.is_empty() {
                    let message = view
                        .localizer
                        .t_with_args("export-done", &fluent_args(&[("count", saved.to_string())]));
                    view.notify(cx, message);
                } else {
                    let message = view.localizer.t_with_args(
                        "export-failed",
                        &fluent_args(&[
                            ("count", saved.to_string()),
                            ("errors", errors.join("; ")),
                        ]),
                    );
                    view.notify(cx, message);
                }
            },
        );
    }

    /// Декомпилирует шрифт в проект: разбор идёт в фоновом потоке.
    fn decompile(&mut self, format: crate::menu::DecompileFormat, cx: &mut Context<Self>) {
        let extension = match format {
            crate::menu::DecompileFormat::TrueType => "ttf",
            crate::menu::DecompileFormat::OpenType => "otf",
            crate::menu::DecompileFormat::Woff => "woff",
            crate::menu::DecompileFormat::Woff2 => "woff2",
            crate::menu::DecompileFormat::Eot => "eot",
        };
        let Some(path) = commands::pick_open_path(extension) else {
            return;
        };
        let label = self.localizer.t("status-decompiling");
        self.run_background(
            cx,
            label,
            move || commands::decompile_file_plain(&path, format),
            |view, result, cx| match result {
                Ok(project) => {
                    let loaded = cx.new(|_| AppState::new());
                    loaded.update(cx, |state, _| {
                        state.project = project;
                    });
                    view.state = loaded;
                    view.close_menu();
                }
                Err(error) => {
                    let message = view
                        .localizer
                        .t_with_args("error-import-font", &fluent_args(&[("error", error)]));
                    view.notify(cx, message);
                }
            },
        );
    }

    /// Запускает долгую операцию в фоновом потоке.
    ///
    /// Пока операция идёт, приложение занято (`AppState::busy`), а статус-бар
    /// показывает локализованную подпись операции. Результат обрабатывается
    /// уже в главном потоке.
    fn run_background<T, F, H>(
        &mut self,
        cx: &mut Context<Self>,
        label: String,
        operation: F,
        on_done: H,
    ) where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
        H: FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    {
        self.state.update(cx, |state, _| {
            state.set_busy(Some(label));
        });

        let task = cx.background_executor().spawn(async move { operation() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                view.state.update(cx, |state, _| {
                    state.set_busy(None);
                });
                on_done(view, result, cx);
            });
        })
        .detach();
    }

    /// Переносит панель в следующую область дока.
    pub fn move_panel_to_next_region(&mut self, panel: PanelId) {
        let current = if self.layout.left.contains(&panel) {
            DockRegion::Left
        } else if self.layout.center.contains(&panel) {
            DockRegion::Center
        } else {
            DockRegion::Right
        };
        let target = match current {
            DockRegion::Left => DockRegion::Center,
            DockRegion::Center => DockRegion::Right,
            DockRegion::Right => DockRegion::Left,
        };
        self.layout.move_panel(panel, target);
    }

    /// Двигает панель по вертикали внутри её области дока.
    pub fn move_panel_vertically(&mut self, panel: PanelId, delta: isize, cx: &mut Context<Self>) {
        self.layout.move_panel_within_region(panel, delta);
        self.sync_layout_settings(cx);
    }

    /// Копирует раскладку дока в настройки и планирует их сохранение.
    fn sync_layout_settings(&mut self, cx: &mut Context<Self>) {
        self.settings.layout = self.layout.clone();
        self.schedule_settings_save(cx);
    }

    /// Планирует сохранение настроек: файл пишется не чаще чем раз в полсекунды.
    fn schedule_settings_save(&mut self, cx: &mut Context<Self>) {
        let revision = self.settings_revision.get() + 1;
        self.settings_revision.set(revision);
        let settings = self.settings.clone();
        let counter = self.settings_revision.clone();

        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTINGS_SAVE_DELAY).await;
            if counter.get() != revision {
                // Настройки изменились снова — их запишет следующая задача.
                return;
            }
            let result = settings.save();
            let _ = this.update(cx, |view, cx| {
                if let Err(error) = result {
                    view.notify(cx, error);
                }
            });
        })
        .detach();
    }

    /// Закрывает открытое меню и его подменю.
    fn close_menu(&mut self) {
        self.open_menu = None;
        self.open_submenu = None;
    }

    /// Показывает уведомление в статус-баре.
    fn notify(&mut self, cx: &mut Context<Self>, message: String) {
        self.state.update(cx, |state, _| {
            state.notify(message);
        });
    }

    /// Запускает мигание курсора в активном текстовом поле.
    ///
    /// Таймер останавливается, как только фокус уходит из текстового поля.
    fn start_caret_blink(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.caret_blink_running = true;
        let _task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(CARET_BLINK_INTERVAL).await;
                let stop = cx
                    .update(|window, cx| {
                        let focused = this
                            .read_with(cx, |view: &RootView, cx: &gpui::App| {
                                window.focused(cx).is_some_and(|focus| {
                                    view.state.read(cx).is_text_field_focused(&focus)
                                })
                            })
                            .unwrap_or(false);
                        if focused {
                            let _ = this.update(cx, |view, cx| {
                                view.state.update(cx, |state, _| {
                                    state.caret_visible = !state.caret_visible;
                                });
                            });
                            window.refresh();
                            false
                        } else {
                            let _ = this.update(cx, |view, _| {
                                view.caret_blink_running = false;
                            });
                            true
                        }
                    })
                    .unwrap_or(true);
                if stop {
                    break;
                }
            }
        });
    }

    fn render_menu_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme(cx);
        let open_menu = self.open_menu;
        let entity: Entity<Self> = cx.entity();

        let mut bar = div()
            .id(SharedString::from("menu-bar"))
            .debug_selector(|| "menu-bar".to_string())
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            // Высота полосы фиксирована: выпадающий список открывается ровно
            // под её нижней границей, без зазора, который курсор пересекал бы
            // на пути к пункту меню.
            .h(px(MENU_BAR_HEIGHT))
            .bg(theme.elevated)
            .border_b_1()
            .border_color(theme.border);

        for menu in self.menus.clone() {
            let menu_id = menu.id;
            let is_open = open_menu == Some(menu_id);
            let label = menu.title.clone();
            let click_entity = entity.clone();

            let title = div()
                .id(SharedString::from(format!("menu-{:?}", menu_id)))
                .debug_selector(|| format!("menu-{menu_id:?}"))
                .relative()
                .px_2()
                .py_1()
                .rounded_md()
                .text_sm()
                .text_color(if is_open { theme.accent } else { theme.text })
                .bg(if is_open {
                    theme.selected
                } else {
                    theme.elevated
                })
                .cursor_pointer()
                .on_click(move |event, _, cx| {
                    let anchor = f32::from(event.position().x);
                    click_entity.update(cx, |view, _| {
                        view.open_menu = if view.open_menu == Some(menu_id) {
                            None
                        } else {
                            Some(menu_id)
                        };
                        view.open_submenu = None;
                        view.menu_anchor = Some(anchor);
                    });
                })
                .child(label);

            bar = bar.child(title);
        }

        bar
    }

    fn render_region(
        &mut self,
        region: DockRegion,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme(cx);
        let mut column = div()
            .flex()
            .flex_col()
            .w(px(width))
            .h_full()
            .bg(theme.panel_background);

        let panels: Vec<_> = self.layout.panels(region).to_vec();
        for panel in panels {
            column = column.child(self.render_panel(panel, window, cx));
        }

        column
    }

    fn render_panel(
        &mut self,
        panel: PanelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme(cx);
        let title = self.localizer.t(panel.title_key());
        let state = self.state.clone();
        let float_state = self.state.clone();
        let move_entity: Entity<Self> = cx.entity();
        let drag_entity: Entity<Self> = cx.entity();

        // Заголовок панели можно перетаскивать по вертикали: порог — 40 пикселей.
        let header = div()
            .id(SharedString::from(format!("panel-header-{:?}", panel)))
            .debug_selector(|| format!("panel-header-{panel:?}"))
            .flex_1()
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, {
                let drag_entity = drag_entity.clone();
                move |event, _, cx| {
                    let y = f32::from(event.position.y);
                    drag_entity.update(cx, |view, _| {
                        view.panel_drag = Some(PanelDrag {
                            panel,
                            last_y: y,
                            offset: 0.0,
                        });
                    });
                }
            })
            .on_mouse_move({
                let drag_entity = drag_entity.clone();
                move |event, _, cx| {
                    let y = f32::from(event.position.y);
                    drag_entity.update(cx, |view, cx| {
                        if view.update_panel_drag(y) {
                            view.sync_layout_settings(cx);
                        }
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                drag_entity.update(cx, |view, _| {
                    view.panel_drag = None;
                });
            })
            .child(title);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_2()
            .p_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(header)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(self.render_panel_button(
                                theme,
                                format!("panel-up-{panel:?}"),
                                "▲",
                                move_entity.clone(),
                                move |view, cx| view.move_panel_vertically(panel, -1, cx),
                            ))
                            .child(self.render_panel_button(
                                theme,
                                format!("panel-down-{panel:?}"),
                                "▼",
                                move_entity.clone(),
                                move |view, cx| view.move_panel_vertically(panel, 1, cx),
                            ))
                            .child(
                                div()
                                    .id(SharedString::from(format!("panel-move-{:?}", panel)))
                                    .px_2()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(theme.hover))
                                    .on_click(move |_, _, cx| {
                                        move_entity.update(cx, |view, cx| {
                                            view.move_panel_to_next_region(panel);
                                            view.sync_layout_settings(cx);
                                        });
                                    })
                                    .child("⇄"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("panel-float-{:?}", panel)))
                                    .px_2()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(theme.hover))
                                    .on_click(move |_, window, cx| {
                                        open_panel_window(panel, float_state.clone(), window, cx);
                                    })
                                    .child("⇱"),
                            ),
                    ),
            )
            .child(crate::panels::render_panel(panel, &state, window, cx))
    }

    /// Кнопка в заголовке панели: перемещение панели по вертикали.
    fn render_panel_button(
        &self,
        theme: Theme,
        id: String,
        label: &'static str,
        entity: Entity<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(id))
            .px_2()
            .rounded_sm()
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover))
            .on_click(move |_, _, cx| {
                entity.update(cx, |view, cx| {
                    action(view, cx);
                });
            })
            .child(label)
    }

    /// Обновляет перетаскивание заголовка панели по вертикали.
    ///
    /// Возвращает `true`, если панель сменила позицию.
    fn update_panel_drag(&mut self, y: f32) -> bool {
        let Some(mut drag) = self.panel_drag else {
            return false;
        };
        drag.offset += y - drag.last_y;
        drag.last_y = y;

        // Каждые 40 пикселей смещения панель меняет позицию на одну.
        let mut moved = false;
        while drag.offset.abs() >= PANEL_DRAG_THRESHOLD {
            let step: isize = if drag.offset > 0.0 { 1 } else { -1 };
            self.layout.move_panel_within_region(drag.panel, step);
            drag.offset -= step as f32 * PANEL_DRAG_THRESHOLD;
            moved = true;
        }
        self.panel_drag = Some(drag);
        moved
    }

    fn render_splitter(
        &mut self,
        theme: Theme,
        region: DragRegion,
        cursor: CursorStyle,
        entity: Entity<Self>,
    ) -> impl IntoElement {
        let id = match region {
            DragRegion::Left => "splitter-left",
            DragRegion::Right => "splitter-right",
        };
        div()
            .id(SharedString::from(id))
            .w(px(SPLITTER_WIDTH))
            .h_full()
            .bg(theme.border)
            .cursor(cursor)
            .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |view, _| {
                    view.drag = Some(region);
                });
            })
    }

    fn render_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme(cx);
        let entity: Entity<Self> = cx.entity();
        let total = f32::from(window.viewport_size().width);
        let total = if total > 0.0 { total } else { 1280.0 };
        let left = (self.layout.ratios[0] * total).clamp(120.0, 640.0);
        let right = (self.layout.ratios[2] * total).clamp(120.0, 640.0);
        let center = (total - left - right).max(200.0);

        div()
            .flex()
            .flex_row()
            .flex_1()
            .bg(theme.background)
            .child(self.render_region(DockRegion::Left, left, window, cx))
            .child(self.render_splitter(
                theme,
                DragRegion::Left,
                CursorStyle::ResizeLeftRight,
                entity.clone(),
            ))
            .child(self.render_region(DockRegion::Center, center, window, cx))
            .child(self.render_splitter(
                theme,
                DragRegion::Right,
                CursorStyle::ResizeLeftRight,
                entity.clone(),
            ))
            .child(self.render_region(DockRegion::Right, right, window, cx))
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme(cx);
        let state = self.state.read(cx);
        let tool = state.tool.active;
        let language = state.language;
        let glyph = state.current_glyph;
        let message = state.toast.clone();
        let busy_label = state.busy_label.clone();
        let tool_name = crate::panels::t(language, tool_status_key(tool));

        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_2()
            .py_1()
            .bg(theme.panel_background)
            .border_t_1()
            .border_color(theme.border)
            .text_sm()
            .text_color(theme.text_muted)
            .child(tool_name)
            .child(format!("U+{:04X}", glyph as u32));

        if let Some(label) = busy_label {
            bar = bar.child(div().text_color(theme.accent).child(label));
        }

        if let Some(message) = message {
            bar = bar.child(div().text_color(theme.text).child(message));
        }

        bar
    }

    /// Верхний слой с открытым выпадающим списком меню и подменю.
    ///
    /// Список рисуется последним, поэтому не перекрывается панелями дока.
    fn render_menu_layer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme(cx);
        let Some(menu_id) = self.open_menu else {
            return div();
        };
        let Some(anchor) = self.menu_anchor else {
            return div();
        };
        let Some(menu) = self.menus.iter().find(|menu| menu.id == menu_id).cloned() else {
            return div();
        };

        let entity: Entity<Self> = cx.entity();
        let on_select: MenuSelectHandler = Rc::new(move |action, cx: &mut App| {
            entity.update(cx, |view, cx| {
                view.apply_action(action, cx);
            });
        });

        let hover_entity: Entity<Self> = cx.entity();
        let on_submenu_hover: SubmenuHoverHandler = Rc::new(move |index, cx: &mut App| {
            hover_entity.update(cx, |view, _| {
                view.open_submenu = index;
            });
        });

        // Правая граница выпадающего списка: подменю примыкает к ней вплотную.
        let dropdown_right_edge = Length::Definite(DefiniteLength::Fraction(1.0));

        let mut layer = div()
            .debug_selector(|| "menu-layer".to_string())
            .absolute()
            .top(px(MENU_BAR_HEIGHT))
            .left(px(anchor))
            .child(render_dropdown(
                &menu,
                &theme,
                on_select.clone(),
                on_submenu_hover,
            ));

        // Открытое подменю — отдельный слой рядом с родительским пунктом.
        let opened = self
            .open_submenu
            .and_then(|index| menu.submenus.get(index).map(|submenu| (index, submenu)));
        if let Some((index, submenu)) = opened {
            // Отступ сверху внутри слоя: пункты меню идут после обычных пунктов.
            let top = MENU_LIST_PADDING + (menu.items.len() + index) as f32 * MENU_ITEM_HEIGHT;
            let hover_entity: Entity<Self> = cx.entity();
            layer = layer.child(
                div()
                    .id(SharedString::from("submenu-layer"))
                    .debug_selector(|| "submenu-layer".to_string())
                    .absolute()
                    .top(px(top))
                    // Подменю начинается ровно у правой границы выпадающего
                    // списка: зазора между ними нет, поэтому курсор не
                    // теряет меню на пути к пункту подменю.
                    .left(dropdown_right_edge)
                    // Пока курсор над подменю, оно остаётся открытым.
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            hover_entity.update(cx, |view, _| {
                                view.open_submenu = Some(index);
                            });
                        }
                    })
                    .child(render_submenu(submenu, &theme, on_select.clone())),
            );
        }
        layer
    }

    /// Обработка горячих клавиш.
    fn handle_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            // Приближение и отдаление холста.
            "alt-=" | "alt-shift-=" | "alt-shift-+" => self.zoom_canvas(ZOOM_STEP, cx),
            "alt--" | "alt-shift--" => self.zoom_canvas(1.0 / ZOOM_STEP, cx),
            _ => {
                let action = match key {
                    "ctrl-n" => Some(MenuAction::NewProject),
                    "ctrl-o" => Some(MenuAction::OpenProject),
                    "ctrl-s" => Some(MenuAction::Save),
                    "ctrl-shift-s" => Some(MenuAction::SaveAs),
                    "ctrl-z" => Some(MenuAction::Undo),
                    "ctrl-y" => Some(MenuAction::Redo),
                    "ctrl-shift-y" => Some(MenuAction::Repeat),
                    "ctrl-x" => Some(MenuAction::Cut),
                    "ctrl-c" => Some(MenuAction::Copy),
                    "ctrl-v" => Some(MenuAction::Paste),
                    "ctrl-a" => Some(MenuAction::SelectAll),
                    "alt-s" => Some(MenuAction::SetTool(ToolId::Cursor)),
                    "alt-p" => Some(MenuAction::SetTool(ToolId::Brush)),
                    "alt-e" => Some(MenuAction::SetTool(ToolId::Eraser)),
                    "alt-l" => Some(MenuAction::SetTool(ToolId::Line)),
                    "alt-b" => Some(MenuAction::SetTool(ToolId::Bezier)),
                    "alt-z" => Some(MenuAction::SetTool(ToolId::Zoom)),
                    _ => None,
                };
                if let Some(action) = action {
                    self.apply_action(action, cx);
                }
            }
        }
    }

    /// Приближает или отдаляет холст вокруг центра области рисования.
    fn zoom_canvas(&mut self, factor: f32, cx: &mut Context<Self>) {
        let (zoom, pan) = {
            let state = self.state.read(cx);
            (state.zoom, state.pan)
        };
        // Границы холста оцениваются по раскладке дока: панель рисования
        // занимает центральную область дока.
        let (total_width, total_height) = self.viewport;
        let left = (self.layout.ratios[0] * total_width).clamp(120.0, 640.0);
        let right = (self.layout.ratios[2] * total_width).clamp(120.0, 640.0);
        let center_width = (total_width - left - right).max(200.0);

        let origin = Point::new(
            left + SPLITTER_WIDTH + PANEL_PADDING,
            MENU_BAR_HEIGHT + PANEL_PADDING + PANEL_HEADER_HEIGHT + TAB_BAR_HEIGHT,
        );
        let width = (center_width - SPLITTER_WIDTH - 2.0 * PANEL_PADDING).max(100.0);
        let height = (total_height - origin.y - PANEL_PADDING - STATUS_BAR_HEIGHT).max(100.0);
        let cursor = Point::new(origin.x + width / 2.0, origin.y + height / 2.0);

        let transform = ViewTransform::new(zoom, pan, origin, width, height);
        let zoomed = transform.zoomed_at(cursor, factor);
        self.state.update(cx, |state, _| {
            state.zoom = zoomed.zoom;
            state.pan = zoomed.pan;
        });
    }

    /// Обновление ширины областей при перетаскивании разделителя.
    fn update_drag(&mut self, position_x: f32, total: f32, cx: &mut Context<Self>) {
        let Some(region) = self.drag else {
            return;
        };
        if total <= 0.0 {
            return;
        }
        let ratio = (position_x / total).clamp(MIN_REGION_RATIO, MAX_REGION_RATIO);
        match region {
            DragRegion::Left => self.layout.ratios[0] = ratio,
            DragRegion::Right => self.layout.ratios[2] = ratio,
        }
        self.layout.ratios[1] = (1.0 - self.layout.ratios[0] - self.layout.ratios[2]).max(0.1);
        cx.notify();
    }

    /// Закрывает открытое меню, если клик был вне его списка.
    fn close_menu_if_clicked_outside(&mut self, x: f32, y: f32) {
        if self.open_menu.is_none() {
            return;
        }
        let anchor = self.menu_anchor.unwrap_or(0.0);
        let Some(menu) = self
            .menus
            .iter()
            .find(|menu| Some(menu.id) == self.open_menu)
        else {
            return;
        };
        let rows = (menu.items.len() + menu.submenus.len()) as f32;
        let height = MENU_LIST_PADDING * 2.0 + rows * MENU_ITEM_HEIGHT;
        // Ширина списка оценивается с запасом: длинные подписи не должны
        // приводить к потере клика по пункту.
        let in_dropdown = x >= anchor
            && x <= anchor + MENU_DROPDOWN_WIDTH + MENU_HIT_TOLERANCE
            && y >= MENU_BAR_HEIGHT
            && y <= MENU_BAR_HEIGHT + height;
        // Подменю занимает узкую полосу по высоте: клик ниже него не попадает
        // в меню и должен закрывать его.
        let in_submenu = self.open_submenu.is_some_and(|index| {
            let Some(submenu) = menu.submenus.get(index) else {
                return false;
            };
            let top = MENU_LIST_PADDING + (menu.items.len() + index) as f32 * MENU_ITEM_HEIGHT;
            let submenu_height =
                MENU_LIST_PADDING * 2.0 + submenu.items.len() as f32 * MENU_ITEM_HEIGHT;
            x >= anchor + MENU_DROPDOWN_WIDTH
                && x <= anchor + MENU_DROPDOWN_WIDTH + SUBMENU_WIDTH
                && y >= MENU_BAR_HEIGHT + top
                && y <= MENU_BAR_HEIGHT + top + submenu_height
        });
        if !in_dropdown && !in_submenu {
            self.close_menu();
        }
    }
}

/// Счётчик кадров для отладочного журнала.
static FRAME_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Время предыдущего кадра: по нему считается период отрисовки.
static LAST_FRAME: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_started = std::time::Instant::now();
        let width = window.viewport_size().width;
        let total = f32::from(width);
        self.viewport = (total, f32::from(window.viewport_size().height));

        // Заголовок окна показывает имя текущего файла проекта.
        window.set_window_title(&format!("FontLord — {}", self.project_file_name(cx)));

        // Курсор в активном текстовом поле мигает.
        let field_focused = window
            .focused(cx)
            .is_some_and(|focus| self.state.read(cx).is_text_field_focused(&focus));
        if field_focused && !self.caret_blink_running {
            self.state.update(cx, |state, _| state.caret_visible = true);
            self.start_caret_blink(window, cx);
        }

        let theme = self.theme(cx);

        {
            // Период между кадрами и время построения интерфейса: по ним
            // видно, где тратится время при рисовании.
            let count = FRAME_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let mut last = LAST_FRAME.lock().expect("время кадра");
            let period = last.map(|previous| previous.elapsed());
            *last = Some(std::time::Instant::now());
            drop(last);
            crate::log_debug!(
                "кадр №{count}: период {:?} построение {:?}",
                period,
                frame_started.elapsed()
            );
        }

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .track_focus(&self.focus)
            .on_key_down({
                let entity: Entity<Self> = cx.entity();
                move |event, _, cx| {
                    let key = shortcut_of(&event.keystroke);
                    entity.update(cx, |view, cx| {
                        view.handle_key(&key, cx);
                    });
                }
            })
            .on_mouse_down(gpui::MouseButton::Left, {
                let entity: Entity<Self> = cx.entity();
                move |event, _, _cx| {
                    crate::log_debug!(
                        "нажатие ЛКМ в окне: ({:.0}, {:.0})",
                        f32::from(event.position.x),
                        f32::from(event.position.y)
                    );
                    let _ = &entity;
                }
            })
            .on_mouse_move({
                let entity: Entity<Self> = cx.entity();
                move |event, _, cx| {
                    // Перетаскивание разделителя идёт только с зажатой левой кнопкой.
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let position = f32::from(event.position.x);
                    entity.update(cx, |view, cx| {
                        view.update_drag(position, total, cx);
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let entity: Entity<Self> = cx.entity();
                move |_, _, cx| {
                    entity.update(cx, |view, _| {
                        view.drag = None;
                        view.panel_drag = None;
                    });
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let entity: Entity<Self> = cx.entity();
                move |event, _, cx| {
                    let position = event.position;
                    entity.update(cx, |view, _| {
                        view.close_menu_if_clicked_outside(
                            f32::from(position.x),
                            f32::from(position.y),
                        );
                    });
                }
            })
            .child(self.render_menu_bar(cx))
            .child(self.render_dock(window, cx))
            .child(self.render_status_bar(cx))
            .child(self.render_menu_layer(cx))
    }
}

impl RootView {
    /// Имя файла проекта для заголовка окна.
    fn project_file_name(&self, cx: &App) -> String {
        let state = self.state.read(cx);
        match &state.project_path {
            Some(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("{}.flproj", state.project.name)),
            None => format!("{}.flproj", state.project.name),
        }
    }
}

/// Ключ перевода названия активного инструмента для статус-бара.
fn tool_status_key(tool: fontlord_core::tools::Tool) -> &'static str {
    match tool {
        fontlord_core::tools::Tool::Cursor => "tool-cursor",
        fontlord_core::tools::Tool::Brush => "tool-brush",
        fontlord_core::tools::Tool::Eraser => "tool-eraser",
        fontlord_core::tools::Tool::Line => "tool-line",
        fontlord_core::tools::Tool::Circle => "tool-circle",
        fontlord_core::tools::Tool::Rectangle => "tool-rectangle",
        fontlord_core::tools::Tool::Triangle => "tool-triangle",
        fontlord_core::tools::Tool::Bezier => "tool-bezier",
        fontlord_core::tools::Tool::Zoom => "tool-zoom",
        fontlord_core::tools::Tool::Transform => "tool-transform",
    }
}

/// Подстановки для локализованного сообщения.
fn fluent_args<'a>(values: &[(&'a str, String)]) -> FluentArgs<'a> {
    let mut args = FluentArgs::new();
    for (key, value) in values {
        args.set(*key, value.clone());
    }
    args
}

/// Строковое представление сочетания клавиш (например `ctrl-shift-s`).
fn shortcut_of(keystroke: &gpui::Keystroke) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if keystroke.modifiers.control {
        parts.push("ctrl");
    }
    if keystroke.modifiers.alt {
        parts.push("alt");
    }
    if keystroke.modifiers.shift {
        parts.push("shift");
    }
    if keystroke.modifiers.platform {
        parts.push("cmd");
    }
    parts.push(keystroke.key.as_str());
    parts.join("-")
}

/// Отдельное окно с одной панелью дока.
struct PanelWindow {
    panel: PanelId,
    state: Entity<AppState>,
}

impl Render for PanelWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::panels::render_panel(self.panel, &self.state, window, cx)
    }
}

/// Открывает панель в отдельном окне.
fn open_panel_window(panel: PanelId, state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    let title = format!("FontLord — {}", panel.title_key());
    let options = gpui::WindowOptions {
        window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
            None,
            gpui::size(px(520.0), px(640.0)),
            cx,
        ))),
        ..Default::default()
    };
    let _ = window;
    let _ = title;
    let _ = cx.open_window(options, |_, cx| {
        cx.new(|_| PanelWindow {
            panel,
            state: state.clone(),
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    /// Создаёт корневой вид в headless-окне.
    fn open_window(cx: &mut TestAppContext) -> Entity<RootView> {
        cx.add_window_view(|_, cx| {
            let state = cx.new(|_| AppState::new());
            RootView::new(state, cx)
        })
        .0
    }

    #[gpui::test]
    fn tool_action_switches_tool(cx: &mut TestAppContext) {
        let view = open_window(cx);

        view.update(cx, |view, cx| {
            view.apply_action(MenuAction::SetTool(ToolId::Cursor), cx);
        });

        let tool = view.read_with(cx, |view: &RootView, cx| view.state.read(cx).tool.active);
        assert_eq!(tool, fontlord_core::tools::Tool::Cursor);
    }

    #[gpui::test]
    fn closing_menu_resets_submenu(cx: &mut TestAppContext) {
        let view = open_window(cx);

        view.update(cx, |view, _| {
            view.open_menu = Some(MenuId::View);
            view.open_submenu = Some(0);
            view.close_menu();
        });

        view.read_with(cx, |view: &RootView, _| {
            assert!(view.open_menu().is_none());
            assert!(view.open_submenu().is_none());
        });
    }
}
