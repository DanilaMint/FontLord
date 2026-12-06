//! Декомпиляция готовых шрифтов в проект FontLord.
//!
//! Поддерживаемые форматы:
//!
//! * TTF и OTF (TrueType- и CFF-контуры) — напрямую;
//! * WOFF — распаковка таблиц через zlib;
//! * WOFF2 — распаковка таблиц через brotli с обратным преобразованием
//!   таблиц `glyf`, `loca` и `hmtx`;
//! * EOT — контейнер Microsoft со вложенным sfnt-шрифтом.
//!
//! Каждый контур глифа превращается в отдельный элемент с
//! [`ElementKind::Imported`]. Квадратичные кривые исходного шрифта
//! переводятся в кубические по точной формуле `c1 = p0 + 2/3 (q - p0)` и
//! `c2 = p2 + 2/3 (q - p2)`.

mod eot;
mod glyf;
mod glyf_points;
mod outline;
mod reader;
mod ttf;
mod woff;
mod woff2;

use std::path::Path;

use fontlord_core::document::Project;
use thiserror::Error;

/// Формат импортируемого шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecompileFormat {
    /// TrueType: контуры в таблице `glyf`.
    TrueType,
    /// OpenType: контуры в таблице `CFF `.
    OpenType,
    /// WOFF 1.0: контейнер со сжатыми таблицами.
    Woff,
    /// WOFF 2.0: контейнер со сжатым потоком таблиц.
    Woff2,
    /// EOT: контейнер Microsoft Embedded OpenType.
    Eot,
}

impl DecompileFormat {
    /// Человекочитаемое имя формата (для сообщений об ошибках).
    pub fn name(self) -> &'static str {
        match self {
            Self::TrueType => "TrueType",
            Self::OpenType => "OpenType",
            Self::Woff => "WOFF",
            Self::Woff2 => "WOFF2",
            Self::Eot => "EOT",
        }
    }
}

/// Ошибка импорта шрифта.
#[derive(Debug, Error)]
pub enum DecompileError {
    /// Ошибка чтения файла.
    #[error("ошибка чтения файла: {0}")]
    Io(#[from] std::io::Error),
    /// Файл не соответствует ожидаемой структуре формата.
    #[error("не удалось разобрать {format}: {message}")]
    Parse {
        /// Имя формата, в котором шёл разбор.
        format: &'static str,
        /// Описание проблемы.
        message: String,
    },
    /// Формат известен, но не поддерживается.
    #[error("формат не поддерживается: {0}")]
    UnsupportedFormat(&'static str),
    /// Данные похожи на шрифт, но шрифтом не являются.
    #[error("некорректный шрифт: {0}")]
    InvalidFont(String),
}

impl DecompileError {
    /// Ошибка разбора формата `format`.
    pub(crate) fn parse(format: &'static str, message: impl Into<String>) -> Self {
        Self::Parse {
            format,
            message: message.into(),
        }
    }

    /// Ошибка разбора sfnt-данных.
    pub(crate) fn invalid_font(message: impl Into<String>) -> Self {
        Self::InvalidFont(message.into())
    }
}

/// Режим параллелизации импорта шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    /// Полностью последовательный импорт.
    Sequential,
    /// Параллельный импорт: работа распределяется по потокам только там,
    /// где объём данных превышает порог включения.
    Parallel,
}

/// Импортирует шрифт из готовых байтов в проект.
///
/// Возвращает ошибку, если формат не распознан или данные повреждены;
/// паника невозможна: все ошибки разбора приводятся к [`DecompileError`].
pub fn decompile_font(bytes: &[u8], format: DecompileFormat) -> Result<Project, DecompileError> {
    decompile_font_with_mode(bytes, format, ImportMode::Parallel)
}

/// Импортирует шрифт из готовых байтов с заданным режимом параллелизма.
///
/// Последовательный режим нужен для проверки паритета: результат должен
/// совпадать с параллельным.
pub fn decompile_font_with_mode(
    bytes: &[u8],
    format: DecompileFormat,
    mode: ImportMode,
) -> Result<Project, DecompileError> {
    match format {
        DecompileFormat::TrueType | DecompileFormat::OpenType => ttf::import_sfnt(bytes, mode),
        DecompileFormat::Woff => {
            let tables = woff::decode(bytes)?;
            ttf::import_tables(&tables, mode)
        }
        DecompileFormat::Woff2 => {
            let tables = woff2::decode(bytes)?;
            ttf::import_tables(&tables, mode)
        }
        DecompileFormat::Eot => {
            let sfnt = eot::decode(bytes)?;
            ttf::import_sfnt(&sfnt, mode)
        }
    }
}

/// Импортирует шрифт из файла в проект.
pub fn decompile_font_from_file(
    path: &Path,
    format: DecompileFormat,
) -> Result<Project, DecompileError> {
    let bytes = std::fs::read(path)?;
    decompile_font(&bytes, format)
}
