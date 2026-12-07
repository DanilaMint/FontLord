//! Корневой вид приложения: меню-бар, док из трёх областей и статус-бар.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, CursorStyle, Entity, FocusHandle, InteractiveElement, IntoElement, Render,
    SharedString, Window, div, px,
};

use fluent_bundle::FluentArgs;
use fontlord_core::document::{Language, ThemeKind};

use crate::commands::{self, CommandOutcome};
use crate::dock::{DockLayout, DockRegion, PanelId};
use crate::l10n::Localizer;
use crate::menu::{
    Menu, MenuAction, MenuId, MenuSelectHandler, ToolId, build_menus, render_dropdown,
};
use crate::state::AppState;
use crate::theme::Theme;

/// Высота полосы меню в пикселях.
const MENU_BAR_HEIGHT: f32 = 32.0;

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
    theme: Theme,
    localizer: Localizer,
    layout: DockLayout,
    menus: Vec<Menu>,
    /// Меню, открытое по клику в текущий момент.
    pub open_menu: Option<MenuId>,
    /// Какой разделитель дока сейчас перетаскивают.
    drag: Option<DragRegion>,
    /// Позиция открытого выпадающего списка по горизонтали (в окне).
    menu_anchor: Option<f32>,
    /// Фокус корневого элемента: на нём висят горячие клавиши всего окна.
    pub focus: FocusHandle,
    /// Мигает ли сейчас курсор в активном текстовом поле.
    caret_blink_running: bool,
}

/// Разделитель дока, который перетаскивают.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragRegion {
    Left,
    Right,
}

impl RootView {
    /// Создаёт корневой вид для указанного языка интерфейса.
    ///
    /// `cx` нужен для создания дескриптора фокуса корневого элемента: без него
    /// окно не получает клавиатурный фокус и горячие клавиши не доставляются.
    pub fn new(language: Language, state: Entity<AppState>, cx: &mut App) -> Self {
        let localizer = Localizer::new(language).unwrap_or_else(|_| {
            // Перевод не должен быть причиной падения: при ошибке берём английский.
            Localizer::new(Language::English).expect("английский перевод всегда доступен")
        });
        let menus = build_menus(&localizer);
        Self {
            state,
            theme: Theme::new(ThemeKind::System),
            localizer,
            layout: DockLayout::default(),
            menus,
            open_menu: None,
            drag: None,
            menu_anchor: None,
            focus: cx.focus_handle(),
            caret_blink_running: false,
        }
    }

    /// Текущая тема оформления.
    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// Раскладка дока.
    pub fn layout(&self) -> &DockLayout {
        &self.layout
    }

    /// Меню приложения.
    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    /// Открытое в данный момент меню.
    pub fn open_menu(&self) -> Option<MenuId> {
        self.open_menu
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
    }

    /// Переключает тему оформления.
    pub fn set_theme(&mut self, cx: &mut Context<Self>, kind: ThemeKind) {
        self.theme = Theme::new(kind);
        self.state.update(cx, |state, _| {
            state.theme = kind;
        });
    }

    /// Выполняет действие меню.
    pub fn apply_action(&mut self, action: MenuAction, cx: &mut Context<Self>) {
        match action {
            MenuAction::NewProject => {
                let fresh = cx.new(|_| AppState::new());
                self.state = fresh;
                self.layout = DockLayout::default();
                self.open_menu = None;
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
                            self.open_menu = None;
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
                            self.open_menu = None;
                        }
                        Err(message) => self.notify(cx, message),
                    }
                }
            }
            MenuAction::Close => {
                let fresh = cx.new(|_| AppState::new());
                self.state = fresh;
                self.open_menu = None;
            }
            MenuAction::Export(format) => {
                let name = self.state.read(cx).project.name.clone();
                let extension = format.extension();
                if let Some(path) =
                    commands::pick_save_path(&format!("{name}.{extension}"), extension)
                {
                    let project = self.state.read(cx).project.clone();
                    match commands::export_to_file(&project, format, &path, &self.localizer) {
                        Ok(()) => self.open_menu = None,
                        Err(message) => self.notify(cx, message),
                    }
                }
            }
            MenuAction::Decompile(format) => {
                let extension = match format {
                    crate::menu::DecompileFormat::TrueType => "ttf",
                    crate::menu::DecompileFormat::OpenType => "otf",
                    crate::menu::DecompileFormat::Woff => "woff",
                    crate::menu::DecompileFormat::Woff2 => "woff2",
                    crate::menu::DecompileFormat::Eot => "eot",
                };
                if let Some(path) = commands::pick_open_path(extension) {
                    match commands::decompile_file(&path, format, &self.localizer) {
                        Ok(project) => {
                            let loaded = cx.new(|_| AppState::new());
                            loaded.update(cx, |state, _| {
                                state.project = project;
                            });
                            self.state = loaded;
                            self.open_menu = None;
                        }
                        Err(message) => self.notify(cx, message),
                    }
                }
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
                self.open_menu = None;
            }
        }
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
        let theme = self.theme;
        let open_menu = self.open_menu;
        let entity: Entity<Self> = cx.entity();

        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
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
                    theme.surface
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
        let theme = self.theme;
        let mut column = div()
            .flex()
            .flex_col()
            .w(px(width))
            .h_full()
            .bg(theme.surface);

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
        let theme = self.theme;
        let title = self.localizer.t(panel.title_key());
        let state = self.state.clone();
        let float_state = self.state.clone();
        let move_entity: Entity<Self> = cx.entity();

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
                    .child(title)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                div()
                                    .id(SharedString::from(format!("panel-move-{:?}", panel)))
                                    .px_2()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(theme.elevated))
                                    .on_click(move |_, _, cx| {
                                        move_entity.update(cx, |view, _| {
                                            view.move_panel_to_next_region(panel);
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
                                    .hover(|style| style.bg(theme.elevated))
                                    .on_click(move |_, window, cx| {
                                        open_panel_window(panel, float_state.clone(), window, cx);
                                    })
                                    .child("⇱"),
                            ),
                    ),
            )
            .child(crate::panels::render_panel(panel, &state, window, cx))
    }

    fn render_splitter(
        &mut self,
        region: DragRegion,
        cursor: CursorStyle,
        entity: Entity<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let id = match region {
            DragRegion::Left => "splitter-left",
            DragRegion::Right => "splitter-right",
        };
        div()
            .id(SharedString::from(id))
            .w(px(4.0))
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
        let theme = self.theme;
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
                DragRegion::Left,
                CursorStyle::ResizeLeftRight,
                entity.clone(),
            ))
            .child(self.render_region(DockRegion::Center, center, window, cx))
            .child(self.render_splitter(
                DragRegion::Right,
                CursorStyle::ResizeLeftRight,
                entity.clone(),
            ))
            .child(self.render_region(DockRegion::Right, right, window, cx))
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let state = self.state.read(cx);
        let tool = state.tool.active;
        let language = state.language;
        let glyph = state.current_glyph;
        let message = state.toast.clone();
        let tool_name = crate::panels::t(language, crate::panels::tools::tool_key(tool));

        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_2()
            .py_1()
            .bg(theme.elevated)
            .border_t_1()
            .border_color(theme.border)
            .text_sm()
            .text_color(theme.text_muted)
            .child(tool_name)
            .child(format!("U+{:04X}", glyph as u32));

        if let Some(message) = message {
            bar = bar.child(div().text_color(theme.text).child(message));
        }

        bar
    }

    /// Верхний слой с открытым выпадающим списком меню.
    ///
    /// Список рисуется последним, поэтому не перекрывается панелями дока.
    fn render_menu_layer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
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

        div()
            .debug_selector(|| "menu-layer".to_string())
            .absolute()
            .top(px(MENU_BAR_HEIGHT))
            .left(px(anchor))
            .child(render_dropdown(&menu, &theme, on_select))
    }

    /// Обработка горячих клавиш.
    fn handle_key(&mut self, key: &str, cx: &mut Context<Self>) {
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
            "alt-s" => Some(MenuAction::SetTool(ToolId::Selection)),
            "alt-p" => Some(MenuAction::SetTool(ToolId::Brush)),
            "alt-e" => Some(MenuAction::SetTool(ToolId::Eraser)),
            "alt-l" => Some(MenuAction::SetTool(ToolId::Line)),
            "alt-b" => Some(MenuAction::SetTool(ToolId::Bezier)),
            _ => None,
        };
        if let Some(action) = action {
            self.apply_action(action, cx);
        }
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
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let total = f32::from(width);

        // Курсор в активном текстовом поле мигает.
        let field_focused = window
            .focused(cx)
            .is_some_and(|focus| self.state.read(cx).is_text_field_focused(&focus));
        if field_focused && !self.caret_blink_running {
            self.state.update(cx, |state, _| state.caret_visible = true);
            self.start_caret_blink(window, cx);
        }

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(self.theme.background)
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
            .on_mouse_move({
                let entity: Entity<Self> = cx.entity();
                move |event, _, cx| {
                    let position = f32::from(event.position.x);
                    entity.update(cx, |view, cx| {
                        view.update_drag(position, total, cx);
                    });
                }
            })
            .child(self.render_menu_bar(cx))
            .child(self.render_dock(window, cx))
            .child(self.render_status_bar(cx))
            .child(self.render_menu_layer(cx))
    }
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
