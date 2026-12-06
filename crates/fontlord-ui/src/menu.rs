//! Модель верхнего меню: список меню, пунктов и их горячих клавиш.

use std::rc::Rc;

use fontlord_core::document::{Language, ThemeKind};
use gpui::prelude::*;
use gpui::{App, IntoElement, SharedString, div, px};

use crate::l10n::Localizer;
use crate::theme::Theme;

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
    Selection,
    Brush,
    Eraser,
    Line,
    Circle,
    Rectangle,
    Triangle,
    Bezier,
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

/// Верхнее меню.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub id: MenuId,
    pub title: String,
    pub items: Vec<MenuItem>,
}

impl Menu {
    pub fn new(id: MenuId, title: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            id,
            title: title.into(),
            items,
        }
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
        Menu::new(
            MenuId::View,
            localizer.t("menu-view"),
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
        Menu::new(
            MenuId::Tools,
            localizer.t("menu-tools"),
            vec![
                MenuItem::new(
                    localizer.t("tool-selection"),
                    Some("Alt+S"),
                    MenuAction::SetTool(ToolId::Selection),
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
            ],
        ),
        Menu::new(
            MenuId::Settings,
            localizer.t("menu-settings"),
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

/// Отрисовка выпадающего списка меню.
///
/// У каждого пункта подпись слева, горячая клавиша — справа приглушённым
/// цветом, как в настольных приложениях.
pub fn render_dropdown(
    menu: &Menu,
    theme: &Theme,
    on_select: MenuSelectHandler,
) -> impl IntoElement {
    let mut list = div()
        .flex()
        .flex_col()
        .min_w(px(220.0))
        .py_1()
        .rounded_md()
        .shadow_md()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border);

    for (index, item) in menu.items.iter().enumerate() {
        let action = item.action;
        let label = item.label.clone();
        let shortcut = item.shortcut.clone();
        let handler = on_select.clone();

        list = list.child(
            div()
                .id(SharedString::from(format!(
                    "menu-item-{}-{index}",
                    menu_index(menu.id)
                )))
                .debug_selector(|| format!("menu-item-{}-{index}", menu_index(menu.id)))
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
            assert!(!menu.items.is_empty(), "меню {} пустое", menu.title);
            for item in menu.items {
                assert!(!item.label.is_empty());
            }
        }
    }

    #[test]
    fn export_formats_have_extensions() {
        assert_eq!(ExportFormat::TrueType.extension(), "ttf");
        assert_eq!(ExportFormat::Woff2.extension(), "woff2");
    }
}
