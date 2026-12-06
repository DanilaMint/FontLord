//! Корневой вид приложения: меню-бар и док из трёх областей.

use gpui::prelude::*;
use gpui::{
    Context, Entity, InteractiveElement, IntoElement, Render, SharedString, Window, div, px,
};

use fontlord_core::document::{Language, ThemeKind};

use crate::dock::{DockLayout, DockRegion, PanelId};
use crate::l10n::Localizer;
use crate::menu::{Menu, MenuId, build_menus};
use crate::theme::Theme;

/// Ширина панелей дока по умолчанию (в пикселях).
const LEFT_WIDTH: f32 = 240.0;
const CENTER_WIDTH: f32 = 520.0;
const RIGHT_WIDTH: f32 = 280.0;

/// Корневой вид главного окна.
pub struct RootView {
    theme: Theme,
    localizer: Localizer,
    layout: DockLayout,
    menus: Vec<Menu>,
    /// Меню, открытое по клику в текущий момент.
    open_menu: Option<MenuId>,
}

impl RootView {
    /// Создаёт корневой вид для указанного языка интерфейса.
    pub fn new(language: Language) -> Self {
        let localizer = Localizer::new(language).unwrap_or_else(|_| {
            // Перевод не должен быть причиной падения: при ошибке берём английский.
            Localizer::new(Language::English).expect("английский перевод всегда доступен")
        });
        let menus = build_menus(&localizer);
        Self {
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
    pub fn set_language(&mut self, language: Language) {
        let Ok(localizer) = Localizer::new(language) else {
            return;
        };
        self.menus = build_menus(&localizer);
        self.localizer = localizer;
    }

    /// Переключает тему оформления.
    pub fn set_theme(&mut self, kind: ThemeKind) {
        self.theme = Theme::new(kind);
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
                    .bg(if is_open {
                        theme.surface
                    } else {
                        theme.elevated
                    })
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

    fn render_region(&self, region: DockRegion, width: f32) -> impl IntoElement {
        let theme = self.theme;
        let mut column = div()
            .flex()
            .flex_col()
            .w(px(width))
            .h_full()
            .bg(theme.surface)
            .border_r_1()
            .border_color(theme.border);

        for panel in self.layout.panels(region) {
            column = column.child(self.render_panel(*panel));
        }

        column
    }

    fn render_panel(&self, panel: PanelId) -> impl IntoElement {
        let theme = self.theme;
        let title = self.localizer.t(panel.title_key());

        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_2()
            .p_2()
            .border_b_1()
            .border_color(theme.border)
            .child(div().text_sm().text_color(theme.text_muted).child(title))
    }

    fn render_dock(&self) -> impl IntoElement {
        let theme = self.theme;

        div()
            .flex()
            .flex_row()
            .flex_1()
            .bg(theme.background)
            .child(self.render_region(DockRegion::Left, LEFT_WIDTH))
            .child(self.render_region(DockRegion::Center, CENTER_WIDTH))
            .child(self.render_region(DockRegion::Right, RIGHT_WIDTH))
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(self.theme.background)
            .child(self.render_menu_bar(cx))
            .child(self.render_dock())
    }
}
