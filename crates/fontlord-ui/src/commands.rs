//! Выполнение команд меню над состоянием приложения.
//!
//! Здесь собрана логика всех пунктов меню: правка документа, инструменты,
//! тема и язык, а также файловые операции (открытие, сохранение, экспорт,
//! декомпиляция). Ошибки возвращаются текстом — интерфейс показывает их тостом.

use std::path::{Path, PathBuf};

use fluent_bundle::FluentArgs;
use fontlord_core::document::{Language, ThemeKind};
use fontlord_core::tools::Tool;
use gpui::App;

use crate::l10n::Localizer;
use crate::menu::{DecompileFormat, ExportFormat, MenuAction};
use crate::state::AppState;

/// Результат выполнения команды.
#[derive(Debug, PartialEq, Eq)]
pub enum CommandOutcome {
    /// Команда выполнена.
    Done,
    /// Команда выполнена, но нужно перестроить меню (смена языка).
    MenuNeedsRebuild,
    /// Команда требует диалога или файловой операции — она обрабатывается отдельно.
    NeedsDialog,
}

/// Команды, которые меняют только состояние документа и инструментов.
pub fn apply_local_command(
    state: &gpui::Entity<AppState>,
    action: MenuAction,
    cx: &mut App,
) -> CommandOutcome {
    match action {
        MenuAction::Undo => {
            state.update(cx, |state, _| {
                state.undo();
            });
            CommandOutcome::Done
        }
        MenuAction::Redo => {
            state.update(cx, |state, _| {
                state.redo();
            });
            CommandOutcome::Done
        }
        MenuAction::Repeat => {
            state.update(cx, |state, _| {
                state.repeat();
            });
            CommandOutcome::Done
        }
        MenuAction::Cut => {
            state.update(cx, |state, _| {
                state.cut_selection();
            });
            CommandOutcome::Done
        }
        MenuAction::Copy => {
            state.update(cx, |state, _| {
                state.copy_selection();
            });
            CommandOutcome::Done
        }
        MenuAction::Paste => {
            state.update(cx, |state, _| {
                state.paste();
            });
            CommandOutcome::Done
        }
        MenuAction::SelectAll => {
            state.update(cx, |state, _| {
                state.select_all();
            });
            CommandOutcome::Done
        }
        MenuAction::SetTool(tool) => {
            state.update(cx, |state, _| {
                state.set_tool(tool_for(tool));
            });
            CommandOutcome::Done
        }
        MenuAction::SetTheme(theme) => {
            state.update(cx, |state, _| {
                state.theme = theme;
            });
            CommandOutcome::Done
        }
        MenuAction::SetLanguage(language) => {
            state.update(cx, |state, _| {
                state.language = language;
            });
            CommandOutcome::MenuNeedsRebuild
        }
        MenuAction::SetOptimization(mode) => {
            state.update(cx, |state, _| {
                state.optimization = mode;
            });
            CommandOutcome::Done
        }
        MenuAction::NewProject
        | MenuAction::OpenProject
        | MenuAction::Save
        | MenuAction::SaveAs
        | MenuAction::Close
        | MenuAction::Export(_)
        | MenuAction::ExportAll
        | MenuAction::Decompile(_)
        | MenuAction::OpenDocs
        | MenuAction::About
        | MenuAction::License => CommandOutcome::NeedsDialog,
    }
}

/// Инструмент интерфейса в терминах ядра.
pub fn tool_for(tool: crate::menu::ToolId) -> Tool {
    match tool {
        crate::menu::ToolId::Cursor => Tool::Cursor,
        crate::menu::ToolId::Brush => Tool::Brush,
        crate::menu::ToolId::Eraser => Tool::Eraser,
        crate::menu::ToolId::Line => Tool::Line,
        crate::menu::ToolId::Circle => Tool::Circle,
        crate::menu::ToolId::Rectangle => Tool::Rectangle,
        crate::menu::ToolId::Triangle => Tool::Triangle,
        crate::menu::ToolId::Bezier => Tool::Bezier,
        crate::menu::ToolId::Zoom => Tool::Zoom,
        crate::menu::ToolId::Transform => Tool::Transform,
    }
}

/// Формат экспорта в терминах крейта форматов.
pub fn export_format(format: ExportFormat) -> fontlord_format::export::ExportFormat {
    match format {
        ExportFormat::TrueType => fontlord_format::export::ExportFormat::TrueType,
        ExportFormat::OpenType => fontlord_format::export::ExportFormat::OpenType,
        ExportFormat::Woff => fontlord_format::export::ExportFormat::Woff,
        ExportFormat::Woff2 => fontlord_format::export::ExportFormat::Woff2,
        ExportFormat::Eot => fontlord_format::export::ExportFormat::Eot,
    }
}

/// Формат импорта в терминах крейта форматов.
pub fn decompile_format(format: DecompileFormat) -> fontlord_format::decompile::DecompileFormat {
    match format {
        DecompileFormat::TrueType => fontlord_format::decompile::DecompileFormat::TrueType,
        DecompileFormat::OpenType => fontlord_format::decompile::DecompileFormat::OpenType,
        DecompileFormat::Woff => fontlord_format::decompile::DecompileFormat::Woff,
        DecompileFormat::Woff2 => fontlord_format::decompile::DecompileFormat::Woff2,
        DecompileFormat::Eot => fontlord_format::decompile::DecompileFormat::Eot,
    }
}

/// Тема оформления из настроек состояния.
pub fn theme_kind(theme: ThemeKind) -> ThemeKind {
    theme
}

/// Язык интерфейса из настроек состояния.
pub fn language(language: Language) -> Language {
    language
}

/// Диалог сохранения проекта: возвращает выбранный путь.
pub fn pick_save_path(default_name: &str, extension: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .add_filter("FontLord", &["flproj", extension])
        .save_file()
}

/// Диалог открытия файла: возвращает выбранный путь.
pub fn pick_open_path(extension: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("FontLord", &[extension])
        .pick_file()
}

/// Диалог выбора каталога: возвращает выбранный путь.
pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

/// Экспорт проекта в файл.
pub fn export_to_file(
    project: &fontlord_core::document::Project,
    format: ExportFormat,
    path: &Path,
    localizer: &Localizer,
) -> Result<(), String> {
    let bytes = fontlord_format::export::export_project(project, export_format(format))
        .map_err(|error| error_message(localizer, "error-export", &error))?;
    std::fs::write(path, bytes)
        .map_err(|error| error_message(localizer, "error-write-file", &error))
}

/// Сохранение проекта в файл.
pub fn save_project_to_file(
    project: &fontlord_core::document::Project,
    path: &Path,
    localizer: &Localizer,
) -> Result<(), String> {
    fontlord_format::project_io::save_project(project, path)
        .map_err(|error| error_message(localizer, "error-save-project", &error))
}

/// Загрузка проекта из файла.
pub fn load_project_from_file(
    path: &Path,
    localizer: &Localizer,
) -> Result<fontlord_core::document::Project, String> {
    fontlord_format::project_io::load_project(path)
        .map_err(|error| error_message(localizer, "error-open-project", &error))
}

/// Импорт шрифта в проект.
pub fn decompile_file(
    path: &Path,
    format: DecompileFormat,
    localizer: &Localizer,
) -> Result<fontlord_core::document::Project, String> {
    fontlord_format::decompile::decompile_font_from_file(path, decompile_format(format))
        .map_err(|error| error_message(localizer, "error-import-font", &error))
}

/// Экспорт проекта в файл без локализации ошибок.
///
/// Нужен для фонового потока: локализатор нельзя переносить в другой поток.
pub fn export_to_file_plain(
    project: &fontlord_core::document::Project,
    format: ExportFormat,
    path: &Path,
) -> Result<(), String> {
    let bytes = fontlord_format::export::export_project(project, export_format(format))
        .map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

/// Импорт шрифта в проект без локализации ошибок (для фонового потока).
pub fn decompile_file_plain(
    path: &Path,
    format: DecompileFormat,
) -> Result<fontlord_core::document::Project, String> {
    fontlord_format::decompile::decompile_font_from_file(path, decompile_format(format))
        .map_err(|error| error.to_string())
}

/// Локализованное сообщение об ошибке по ключу перевода.
fn error_message(localizer: &Localizer, key: &str, error: &dyn std::fmt::Display) -> String {
    let mut args = FluentArgs::new();
    args.set("error", error.to_string());
    localizer.t_with_args(key, &args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::ToolId;

    #[test]
    fn tool_mapping_covers_all_tools() {
        let tools = [
            ToolId::Cursor,
            ToolId::Brush,
            ToolId::Eraser,
            ToolId::Line,
            ToolId::Circle,
            ToolId::Rectangle,
            ToolId::Triangle,
            ToolId::Bezier,
            ToolId::Zoom,
            ToolId::Transform,
        ];
        let mapped: Vec<Tool> = tools.into_iter().map(tool_for).collect();
        assert_eq!(mapped.len(), 10);
        assert!(mapped.contains(&Tool::Bezier));
        assert!(mapped.contains(&Tool::Zoom));
        assert!(mapped.contains(&Tool::Transform));
    }

    #[test]
    fn export_and_decompile_formats_map_to_crate_types() {
        assert!(matches!(
            export_format(ExportFormat::Woff2),
            fontlord_format::export::ExportFormat::Woff2
        ));
        assert!(matches!(
            decompile_format(DecompileFormat::Eot),
            fontlord_format::decompile::DecompileFormat::Eot
        ));
    }
}
