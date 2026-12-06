//! Экспорт проекта FontLord в файлы шрифтов.
//!
//! Поддерживаются пять форматов:
//!
//! * [`ExportFormat::TrueType`] — `.ttf`, квадратичные контуры в `glyf`;
//! * [`ExportFormat::OpenType`] — `.otf`, OpenType-контейнер с таблицами
//!   `glyf` (см. модуль [`otf`], там же описано отклонение от плана);
//! * [`ExportFormat::Woff`] — `.woff`, сжатые zlib таблицы;
//! * [`ExportFormat::Woff2`] — `.woff2`, единый поток Brotli;
//! * [`ExportFormat::Eot`] — `.eot`, заголовок EOT и вложенный шрифт.
//!
//! По умолчанию шрифт собирается параллельно ([`BuildMode::Parallel`]);
//! последовательный режим ([`BuildMode::Sequential`]) доступен через
//! [`export_project_with_mode`] и нужен, например, для проверки паритета
//! результатов.
//!
//! Пример:
//!
//! ```no_run
//! use fontlord_format::export::{export_project, ExportFormat};
//! use fontlord_core::document::Project;
//!
//! let project = Project::default();
//! let bytes = export_project(&project, ExportFormat::TrueType)?;
//! # Ok::<(), fontlord_format::export::ExportError>(())
//! ```

pub mod curves;
pub(crate) mod eot;
pub(crate) mod gsub;
pub(crate) mod otf;
pub(crate) mod plan;
pub(crate) mod sfnt;
pub(crate) mod tables;
pub(crate) mod ttf;
pub(crate) mod woff;
pub(crate) mod woff2;

use std::path::Path;

use fontlord_core::document::Project;

use plan::build_plan;

/// Формат экспорта шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// TrueType (`.ttf`).
    TrueType,
    /// OpenType (`.otf`).
    OpenType,
    /// WOFF 1.0 (`.woff`).
    Woff,
    /// WOFF 2.0 (`.woff2`).
    Woff2,
    /// Embedded OpenType (`.eot`).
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

/// Ошибка экспорта шрифта.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Проект нельзя превратить в шрифт (пустой, с битыми координатами и т. п.).
    #[error("некорректный проект: {0}")]
    InvalidProject(String),
    /// Формат не поддерживается.
    #[error("формат не поддерживается: {0}")]
    UnsupportedFormat(&'static str),
    /// Ошибка сборки шрифта.
    #[error("ошибка сборки шрифта: {0}")]
    Font(String),
    /// Ошибка чтения или записи файла.
    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),
}

/// Режим параллелизации сборки шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildMode {
    /// Полностью последовательная сборка.
    Sequential,
    /// Параллельная сборка: работа распределяется по потокам только там,
    /// где объём данных превышает порог включения.
    Parallel,
}

/// Экспортирует проект в выбранный формат и возвращает байты файла.
pub fn export_project(project: &Project, format: ExportFormat) -> Result<Vec<u8>, ExportError> {
    export_project_with_mode(project, format, BuildMode::Parallel)
}

/// Экспортирует проект в выбранный формат с заданным режимом параллелизма.
///
/// Последовательный режим нужен для проверки паритета: результат должен
/// совпадать с параллельным байт в байт.
pub fn export_project_with_mode(
    project: &Project,
    format: ExportFormat,
    mode: BuildMode,
) -> Result<Vec<u8>, ExportError> {
    let plan = build_plan(project, mode)?;
    match format {
        ExportFormat::TrueType => ttf::build_ttf(&plan),
        ExportFormat::OpenType => otf::build_otf(&plan),
        ExportFormat::Woff => woff::build_woff(&plan),
        ExportFormat::Woff2 => woff2::build_woff2(&plan),
        ExportFormat::Eot => eot::build_eot(&plan),
    }
}

/// Экспортирует проект в выбранный формат и записывает результат в файл.
pub fn export_project_to_file(
    project: &Project,
    format: ExportFormat,
    path: &Path,
) -> Result<(), ExportError> {
    let bytes = export_project(project, format)?;
    std::fs::write(path, bytes)?;
    Ok(())
}
