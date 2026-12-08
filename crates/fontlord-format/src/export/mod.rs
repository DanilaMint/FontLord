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

use std::path::{Path, PathBuf};

use fontlord_core::document::Project;
use rayon::prelude::*;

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

/// Результат экспорта проекта в один формат.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportResult {
    /// Формат, в который собирался шрифт.
    pub format: ExportFormat,
    /// Путь к записанному файлу; `None`, если сборка или запись не удалась.
    pub path: Option<PathBuf>,
    /// Текст ошибки, если экспорт не удался.
    pub error: Option<String>,
}

/// Все форматы, которые собираются при экспорте «всё».
const ALL_FORMATS: [ExportFormat; 5] = [
    ExportFormat::TrueType,
    ExportFormat::OpenType,
    ExportFormat::Woff,
    ExportFormat::Woff2,
    ExportFormat::Eot,
];

/// Экспортирует проект во все поддерживаемые форматы в указанный каталог.
///
/// Форматы собираются параллельно. Ошибка одного формата не мешает остальным:
/// для каждого формата возвращается отдельный результат.
pub fn export_project_all_to_dir(project: &Project, dir: &Path) -> Vec<ExportResult> {
    let name = sanitize_file_stem(&project.name);
    ALL_FORMATS
        .into_par_iter()
        .map(|format| {
            let path = dir.join(format!("{name}.{}", format.extension()));
            match export_project_to_file(project, format, &path) {
                Ok(()) => ExportResult {
                    format,
                    path: Some(path),
                    error: None,
                },
                Err(error) => ExportResult {
                    format,
                    path: None,
                    error: Some(error.to_string()),
                },
            }
        })
        .collect()
}

/// Имя проекта, пригодное для имени файла.
///
/// Разделители пути убираются: имя файла не должно уводить запись за пределы
/// выбранного каталога.
fn sanitize_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fontlord_core::document::{ElementKind, Glyph};
    use fontlord_core::geometry::Point;
    use fontlord_core::tools::shapes;

    /// Проект с одним простым глифом: он экспортируется во все форматы.
    fn sample_project() -> Project {
        let mut project = Project {
            name: "TestFont".to_string(),
            ..Project::default()
        };
        let mut next_id = 0u64;
        let mut glyph = Glyph::new('A');
        glyph.add_element(
            ElementKind::Shape,
            shapes::rectangle(Point::new(0.0, 0.0), Point::new(300.0, 700.0)),
            &mut next_id,
        );
        glyph.update_advance_width(50);
        project.glyphs.push(glyph);
        project
    }

    #[test]
    fn all_formats_are_exported_into_directory() {
        let project = sample_project();
        let dir = std::env::temp_dir().join("fontlord-export-all");
        std::fs::create_dir_all(&dir).expect("каталог создан");

        let results = export_project_all_to_dir(&project, &dir);
        assert_eq!(results.len(), 5);
        for result in &results {
            assert!(
                result.error.is_none(),
                "ошибка экспорта: {:?}",
                result.error
            );
            let path = result.path.as_ref().expect("файл записан");
            assert!(path.exists(), "файл не создан: {path:?}");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn file_names_stay_inside_target_directory() {
        let mut project = sample_project();
        project.name = "Bad/Name".to_string();
        let dir = std::env::temp_dir().join("fontlord-export-all-names");
        std::fs::create_dir_all(&dir).expect("каталог создан");

        let results = export_project_all_to_dir(&project, &dir);
        assert_eq!(results.len(), 5);
        for result in &results {
            let path = result.path.as_ref().expect("файл записан");
            assert!(path.starts_with(&dir), "файл вне каталога: {path:?}");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn file_stem_is_sanitized() {
        assert_eq!(sanitize_file_stem("a/b"), "a_b");
        assert_eq!(sanitize_file_stem("   "), "Untitled");
    }
}
