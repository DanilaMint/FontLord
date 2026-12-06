//! Корневой вид приложения: меню-бар, док из трёх областей и статус-бар.
//!
//! Дальнейшая доработка (выпадающие списки меню, сплиттеры, перетаскивание
//! панелей, вынос в отдельное окно) — за агентом `ui-menu-dock`.

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, InteractiveElement, IntoElement, Render, SharedString, Window, div, px,
};

use fontlord_core::document::{Language, ThemeKind};

use crate::dock::{DockLayout, DockRegion};
use crate::l10n::Localizer;
use crate::menu::{Menu, MenuId, build_menus};
use crate::state::AppState;
use crate::theme::Theme;

/// Ширина панелей дока по умолчанию (в пикселях).
const LEFT_WIDTH: f32 = 240.0;
const CENTER_WIDTH: f32 = 520.0;
const RIGHT_WIDTH: f32 = 280.0;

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
}

impl RootView {
    /// Создаёт корневой вид для указанного языка интерфейса.
    pub fn new(language: Language, state: Entity<AppState>) -> Self {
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

        for menu in &self.menus {
            let menu_id = menu.id;
            let is_open = open_menu == Some(menu_id);
            let label = menu.title.clone();
            let click_entity = entity.clone();

            bar = bar.child(
                div()
                    .id(SharedString::from(format!("menu-{menu_id:?}")))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .text_color(if is_open { theme.accent } else { theme.text })
                    .bg(if is_open { theme.surface } else { theme.elevated })
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        click_entity.update(cx, |view, _| {
                            view.open_menu = if view.open_menu == Some(menu_id) {
                                None
                            } else {
                                Some(menu_id)
                            };
                        });
                    })
                    .child(label),
            );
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
            .bg(theme.surface)
            .border_r_1()
            .border_color(theme.border);

        let panels: Vec<_> = self.layout.panels(region).to_vec();
        for panel in panels {
            column = column.child(crate::panels::render_panel(panel, &self.state, window, cx));
        }

        column
    }

    fn render_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        div()
            .flex()
            .flex_row()
            .flex_1()
            .bg(theme.background)
            .child(self.render_region(DockRegion::Left, LEFT_WIDTH, window, cx))
            .child(self.render_region(DockRegion::Center, CENTER_WIDTH, window, cx))
            .child(self.render_region(DockRegion::Right, RIGHT_WIDTH, window, cx))
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let state = self.state.read(cx);
        let tool = state.tool.active;
        let glyph = state.current_glyph;

        div()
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
            .child(format!("{tool:?}"))
            .child(format!("U+{:04X}", glyph as u32))
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(self.theme.background)
            .child(self.render_menu_bar(cx))
            .child(self.render_dock(window, cx))
            .child(self.render_status_bar(cx))
    }
}
