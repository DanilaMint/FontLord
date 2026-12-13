//! Модель верхнего меню: список меню, пунктов и их горячих клавиш.

use std::rc::Rc;

use fontlord_core::document::{Language, ThemeKind};
use fontlord_core::tools::OptimizationMode;
use gpui::prelude::*;
use gpui::{App, IntoElement, SharedString, div, px};

use crate::l10n::Localizer;
use crate::theme::Theme;

/// Ширина выпадающего списка меню в пикселях.
pub const MENU_DROPDOWN_WIDTH: f32 = 220.0;

/// Ширина раскрытого подменю в пикселях.
pub const SUBMENU_WIDTH: f32 = 200.0;

/// Обработчик выбора пункта меню.
pub type MenuSelectHandler = Rc<dyn Fn(MenuAction, &mut App)>;

/// Идентификатор верхнего меню.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuId {
    File,
    Export,
    Decompile,
    Edit,
    View,
    Tools,
    Settings,
    Help,
}

/// Формат экспорта шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    TrueType,
    OpenType,
    Woff,
    Woff2,
    Eot,
}

impl ExportFormat {
    /// Расширение файла для формата.
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::TrueType => "ttf",
            ExportFormat::OpenType => "otf",
            ExportFormat::Woff => "woff",
            ExportFormat::Woff2 => "woff2",
            ExportFormat::Eot => "eot",
        }
    }
}

/// Формат декомпиляции шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecompileFormat {
    TrueType,
    OpenType,
    Woff,
    Woff2,
    Eot,
}

/// Инструмент рисования.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolId {
    Cursor,
    Brush,
    Eraser,
    Line,
    Circle,
    Rectangle,
    Triangle,
    Bezier,
    Zoom,
    Transform,
}

/// Действие пункта меню.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    NewProject,
    OpenProject,
    Save,
    SaveAs,
    Close,
    Export(ExportFormat),
    /// Экспорт проекта во все поддерживаемые форматы сразу.
    ExportAll,
    Decompile(DecompileFormat),
    Undo,
    Redo,
    Repeat,
    Cut,
    Copy,
    Paste,
    SelectAll,
    SetTheme(ThemeKind),
    SetTool(ToolId),
    SetLanguage(Language),
    /// Режим оптимизации росчерка кисти.
    SetOptimization(OptimizationMode),
    OpenDocs,
    About,
    License,
}

/// Пункт меню.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub label: String,
    /// Подпись горячей клавиши (например, `Ctrl+N`); показывается серым.
    pub shortcut: Option<String>,
    pub action: MenuAction,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, shortcut: Option<&str>, action: MenuAction) -> Self {
        Self {
            label: label.into(),
            shortcut: shortcut.map(str::to_string),
            action,
        }
    }
}

/// Вложенный список пункта меню: раскрывается по наведению.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSubmenu {
    /// Название группы (например, «Тема»).
    pub label: String,
    /// Пункты группы.
    pub items: Vec<MenuItem>,
}

impl MenuSubmenu {
    pub fn new(label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            items,
        }
    }
}

/// Верхнее меню.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub id: MenuId,
    pub title: String,
    /// Обычные пункты меню.
    pub items: Vec<MenuItem>,
    /// Вложенные списки: по умолчанию свёрнуты, раскрываются по наведению.
    pub submenus: Vec<MenuSubmenu>,
}

impl Menu {
    pub fn new(id: MenuId, title: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            id,
            title: title.into(),
            items,
            submenus: Vec::new(),
        }
    }

    /// Меню с вложенными списками.
    pub fn with_submenus(mut self, submenus: Vec<MenuSubmenu>) -> Self {
        self.submenus = submenus;
        self
    }
}

/// Строит полный набор меню приложения.
pub fn build_menus(localizer: &Localizer) -> Vec<Menu> {
    vec![
        Menu::new(
            MenuId::File,
            localizer.t("menu-file"),
            vec![
                MenuItem::new(
                    localizer.t("file-new"),
                    Some("Ctrl+N"),
                    MenuAction::NewProject,
                ),
                MenuItem::new(
                    localizer.t("file-open"),
                    Some("Ctrl+O"),
                    MenuAction::OpenProject,
                ),
                MenuItem::new(localizer.t("file-save"), Some("Ctrl+S"), MenuAction::Save),
                MenuItem::new(
                    localizer.t("file-save-as"),
                    Some("Shift+Ctrl+S"),
                    MenuAction::SaveAs,
                ),
                MenuItem::new(localizer.t("file-close"), None, MenuAction::Close),
            ],
        ),
        Menu::new(
            MenuId::Export,
            localizer.t("menu-export"),
            vec![
                MenuItem::new(localizer.t("export-all"), None, MenuAction::ExportAll),
                MenuItem::new(
                    localizer.t("export-truetype"),
                    None,
                    MenuAction::Export(ExportFormat::TrueType),
                ),
                MenuItem::new(
                    localizer.t("export-opentype"),
                    None,
                    MenuAction::Export(ExportFormat::OpenType),
                ),
                MenuItem::new(
                    localizer.t("export-woff"),
                    None,
                    MenuAction::Export(ExportFormat::Woff),
                ),
                MenuItem::new(
                    localizer.t("export-woff2"),
                    None,
                    MenuAction::Export(ExportFormat::Woff2),
                ),
                MenuItem::new(
                    localizer.t("export-eot"),
                    None,
                    MenuAction::Export(ExportFormat::Eot),
                ),
            ],
        ),
        Menu::new(
            MenuId::Decompile,
            localizer.t("menu-decompile"),
            vec![
                MenuItem::new(
                    localizer.t("decompile-truetype"),
                    None,
                    MenuAction::Decompile(DecompileFormat::TrueType),
                ),
                MenuItem::new(
                    localizer.t("decompile-opentype"),
                    None,
                    MenuAction::Decompile(DecompileFormat::OpenType),
                ),
                MenuItem::new(
                    localizer.t("decompile-woff"),
                    None,
                    MenuAction::Decompile(DecompileFormat::Woff),
                ),
                MenuItem::new(
                    localizer.t("decompile-woff2"),
                    None,
                    MenuAction::Decompile(DecompileFormat::Woff2),
                ),
                MenuItem::new(
                    localizer.t("decompile-eot"),
                    None,
                    MenuAction::Decompile(DecompileFormat::Eot),
                ),
            ],
        ),
        Menu::new(
            MenuId::Edit,
            localizer.t("menu-edit"),
            vec![
                MenuItem::new(localizer.t("edit-undo"), Some("Ctrl+Z"), MenuAction::Undo),
                MenuItem::new(localizer.t("edit-redo"), Some("Ctrl+Y"), MenuAction::Redo),
                MenuItem::new(
                    localizer.t("edit-repeat"),
                    Some("Shift+Ctrl+Y"),
                    MenuAction::Repeat,
                ),
                MenuItem::new(localizer.t("edit-cut"), Some("Ctrl+X"), MenuAction::Cut),
                MenuItem::new(localizer.t("edit-copy"), Some("Ctrl+C"), MenuAction::Copy),
                MenuItem::new(localizer.t("edit-paste"), Some("Ctrl+V"), MenuAction::Paste),
                MenuItem::new(
                    localizer.t("edit-select-all"),
                    Some("Ctrl+A"),
                    MenuAction::SelectAll,
                ),
            ],
        ),
        Menu::new(MenuId::View, localizer.t("menu-view"), Vec::new()).with_submenus(vec![
            MenuSubmenu::new(
                localizer.t("menu-view-theme"),
                vec![
                    MenuItem::new(
                        localizer.t("view-theme-dark"),
                        None,
                        MenuAction::SetTheme(ThemeKind::Dark),
                    ),
                    MenuItem::new(
                        localizer.t("view-theme-light"),
                        None,
                        MenuAction::SetTheme(ThemeKind::Light),
                    ),
                    MenuItem::new(
                        localizer.t("view-theme-system"),
                        None,
                        MenuAction::SetTheme(ThemeKind::System),
                    ),
                ],
            ),
        ]),
        Menu::new(
            MenuId::Tools,
            localizer.t("menu-tools"),
            vec![
                MenuItem::new(
                    localizer.t("tool-cursor"),
                    Some("Alt+S"),
                    MenuAction::SetTool(ToolId::Cursor),
                ),
                MenuItem::new(
                    localizer.t("tool-brush"),
                    Some("Alt+P"),
                    MenuAction::SetTool(ToolId::Brush),
                ),
                MenuItem::new(
                    localizer.t("tool-eraser"),
                    Some("Alt+E"),
                    MenuAction::SetTool(ToolId::Eraser),
                ),
                MenuItem::new(
                    localizer.t("tool-line"),
                    Some("Alt+L"),
                    MenuAction::SetTool(ToolId::Line),
                ),
                MenuItem::new(
                    localizer.t("tool-circle"),
                    None,
                    MenuAction::SetTool(ToolId::Circle),
                ),
                MenuItem::new(
                    localizer.t("tool-rectangle"),
                    None,
                    MenuAction::SetTool(ToolId::Rectangle),
                ),
                MenuItem::new(
                    localizer.t("tool-triangle"),
                    None,
                    MenuAction::SetTool(ToolId::Triangle),
                ),
                MenuItem::new(
                    localizer.t("tool-bezier"),
                    Some("Alt+B"),
                    MenuAction::SetTool(ToolId::Bezier),
                ),
                MenuItem::new(
                    localizer.t("tool-zoom"),
                    Some("Alt+Z"),
                    MenuAction::SetTool(ToolId::Zoom),
                ),
                MenuItem::new(
                    localizer.t("tool-transform"),
                    None,
                    MenuAction::SetTool(ToolId::Transform),
                ),
            ],
        ),
        Menu::new(MenuId::Settings, localizer.t("menu-settings"), Vec::new()).with_submenus(vec![
            MenuSubmenu::new(
                localizer.t("menu-settings-language"),
                vec![
                    MenuItem::new(
                        localizer.t("settings-language-english"),
                        None,
                        MenuAction::SetLanguage(Language::English),
                    ),
                    MenuItem::new(
                        localizer.t("settings-language-russian"),
                        None,
                        MenuAction::SetLanguage(Language::Russian),
                    ),
                ],
            ),
            MenuSubmenu::new(
                localizer.t("menu-settings-optimization"),
                vec![
                    MenuItem::new(
                        localizer.t("optimization-aggressive"),
                        None,
                        MenuAction::SetOptimization(OptimizationMode::Aggressive),
                    ),
                    MenuItem::new(
                        localizer.t("optimization-balanced"),
                        None,
                        MenuAction::SetOptimization(OptimizationMode::Balanced),
                    ),
                    MenuItem::new(
                        localizer.t("optimization-none"),
                        None,
                        MenuAction::SetOptimization(OptimizationMode::None),
                    ),
                ],
            ),
        ]),
        Menu::new(
            MenuId::Help,
            localizer.t("menu-help"),
            vec![
                MenuItem::new(localizer.t("help-docs"), None, MenuAction::OpenDocs),
                MenuItem::new(localizer.t("help-about"), None, MenuAction::About),
                MenuItem::new(localizer.t("help-license"), None, MenuAction::License),
            ],
        ),
    ]
}

/// Обработчик открытия пункта с вложенным списком.
///
/// `Some(index)` — открыть подменю с таким индексом, `None` — закрыть
/// открытое подменю. Уход курсора с пункта подменю подменю не закрывает:
/// список остаётся открытым, пока не кликнут мышью.
pub type SubmenuHoverHandler = Rc<dyn Fn(Option<usize>, &mut App)>;

/// Отрисовка выпадающего списка меню.
///
/// У каждого пункта подпись слева, горячая клавиша — справа приглушённым
/// цветом, как в настольных приложениях. Пункты с вложенными списками
/// помечены значком `▶`; сами списки свёрнуты и раскрываются по наведению.
pub fn render_dropdown(
    menu: &Menu,
    theme: &Theme,
    on_select: MenuSelectHandler,
    on_submenu_hover: SubmenuHoverHandler,
) -> impl IntoElement {
    let mut list = div()
        .id(SharedString::from("menu-dropdown"))
        .debug_selector(|| "menu-dropdown".to_string())
        .flex()
        .flex_col()
        .min_w(px(MENU_DROPDOWN_WIDTH))
        .py_1()
        .rounded_md()
        .shadow_md()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border);

    for (index, item) in menu.items.iter().enumerate() {
        list = list.child(render_item(menu, index, item, theme, &on_select));
    }

    for (index, submenu) in menu.submenus.iter().enumerate() {
        list = list.child(render_submenu_entry(
            menu,
            index,
            submenu,
            theme,
            &on_submenu_hover,
        ));
    }

    list
}

/// Пункт выпадающего списка меню.
fn render_item(
    menu: &Menu,
    index: usize,
    item: &MenuItem,
    theme: &Theme,
    on_select: &MenuSelectHandler,
) -> impl IntoElement {
    let action = item.action;
    let label = item.label.clone();
    let shortcut = item.shortcut.clone();
    let handler = on_select.clone();
    let selector = format!("menu-item-{}-{index}", menu_index(menu.id));

    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .px_3()
        .py_1()
        .text_sm()
        .text_color(theme.text)
        .cursor_pointer()
        .hover(|style| style.bg(theme.elevated))
        .on_click(move |_, _, cx| handler(action, cx))
        // Обычный пункт не закрывает раскрытое подменю: список живёт до
        // клика мышью.
        .child(label)
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(shortcut.unwrap_or_default()),
        )
}

/// Пункт с вложенным списком: название группы и значок раскрытия.
fn render_submenu_entry(
    menu: &Menu,
    index: usize,
    submenu: &MenuSubmenu,
    theme: &Theme,
    on_submenu_hover: &SubmenuHoverHandler,
) -> impl IntoElement {
    let label = submenu.label.clone();
    let hover_handler = on_submenu_hover.clone();
    let click_handler = on_submenu_hover.clone();
    let selector = format!("menu-submenu-{}-{index}", menu_index(menu.id));

    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .px_3()
        .py_1()
        .text_sm()
        .text_color(theme.text)
        .cursor_pointer()
        .hover(|style| style.bg(theme.elevated))
        // Наведение открывает подменю, но не закрывает его: иначе курсор,
        // переходящий от пункта к подменю, терял бы раскрытый список.
        .on_hover(move |hovered, _, cx| {
            if *hovered {
                hover_handler(Some(index), cx);
            }
        })
        // Клик оставляет подменю открытым: список закрывается только кликом
        // мыши в стороне от меню.
        .on_click(move |_, _, cx| {
            click_handler(Some(index), cx);
        })
        .child(label)
        .child(div().text_sm().text_color(theme.text_muted).child("▶"))
}

/// Отрисовка раскрытого вложенного списка.
pub fn render_submenu(
    submenu: &MenuSubmenu,
    theme: &Theme,
    on_select: MenuSelectHandler,
) -> impl IntoElement {
    let mut list = div()
        .id(SharedString::from("submenu-list"))
        .debug_selector(|| "submenu-list".to_string())
        .flex()
        .flex_col()
        .min_w(px(SUBMENU_WIDTH))
        .py_1()
        .rounded_md()
        .shadow_md()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border);

    for (index, item) in submenu.items.iter().enumerate() {
        let action = item.action;
        let label = item.label.clone();
        let shortcut = item.shortcut.clone();
        let handler = on_select.clone();
        list = list.child(
            div()
                .id(SharedString::from(format!("submenu-item-{index}")))
                .debug_selector(|| format!("submenu-item-{index}"))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .px_3()
                .py_1()
                .text_sm()
                .text_color(theme.text)
                .cursor_pointer()
                .hover(|style| style.bg(theme.elevated))
                .on_click(move |_, _, cx| handler(action, cx))
                .child(label)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(shortcut.unwrap_or_default()),
                ),
        );
    }

    list
}

/// Порядковый номер меню — используется для уникальных идентификаторов
/// элементов выпадающего списка.
fn menu_index(id: MenuId) -> u8 {
    match id {
        MenuId::File => 0,
        MenuId::Export => 1,
        MenuId::Decompile => 2,
        MenuId::Edit => 3,
        MenuId::View => 4,
        MenuId::Tools => 5,
        MenuId::Settings => 6,
        MenuId::Help => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fontlord_core::document::Language;

    #[test]
    fn every_menu_item_has_action() {
        let localizer = Localizer::new(Language::English).expect("перевод загружается");
        for menu in build_menus(&localizer) {
            assert!(
                !menu.items.is_empty() || !menu.submenus.is_empty(),
                "меню {} пустое",
                menu.title
            );
            for item in menu.items {
                assert!(!item.label.is_empty());
            }
            for submenu in menu.submenus {
                assert!(
                    !submenu.items.is_empty(),
                    "подменю {} пустое",
                    submenu.label
                );
                for item in submenu.items {
                    assert!(!item.label.is_empty());
                }
            }
        }
    }

    #[test]
    fn view_and_settings_menus_have_submenus() {
        let localizer = Localizer::new(Language::English).expect("перевод загружается");
        let menus = build_menus(&localizer);
        let view = menus
            .iter()
            .find(|menu| menu.id == MenuId::View)
            .expect("меню «Вид» есть");
        assert!(!view.submenus.is_empty(), "у меню «Вид» есть подменю");
        let settings = menus
            .iter()
            .find(|menu| menu.id == MenuId::Settings)
            .expect("меню «Настройки» есть");
        assert!(
            !settings.submenus.is_empty(),
            "у меню «Настройки» есть подменю"
        );
    }

    #[test]
    fn export_formats_have_extensions() {
        assert_eq!(ExportFormat::TrueType.extension(), "ttf");
        assert_eq!(ExportFormat::Woff2.extension(), "woff2");
    }
}
