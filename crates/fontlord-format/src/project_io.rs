//! Чтение и запись файла проекта FontLord (`.flproj`).
//!
//! Формат проекта — zip-архив со следующей структурой:
//!
//! - `project.json` — метаданные проекта (имя, метрики, настройки, версия
//!   формата, список глифов и лигатур);
//! - `glyphs/<КОДПУНКТ>.json` — содержимое одного глифа (его элементы);
//! - `ligatures.json` — лигатуры вместе с глифами лигатур.
//!
//! Код пункта записывается в hex-виде (`glyphs/0041.json`), поэтому имя файла
//! безопасно для любого символа.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use fontlord_core::document::{Element, Glyph, Ligature, Project, Settings};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Расширение файла проекта (без точки).
pub const PROJECT_FILE_EXTENSION: &str = "flproj";

/// Версия формата файла проекта, которую умеет читать этот крейт.
pub const PROJECT_FORMAT_VERSION: u32 = 1;

/// Имя файла метаданных проекта внутри архива.
const PROJECT_MANIFEST: &str = "project.json";

/// Имя файла лигатур внутри архива.
const LIGATURES_FILE: &str = "ligatures.json";

/// Каталог с содержимым глифов внутри архива.
const GLYPHS_DIR: &str = "glyphs";

/// Ошибки чтения и записи файла проекта.
#[derive(Debug, thiserror::Error)]
pub enum ProjectIoError {
    /// Ошибка файловой системы.
    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),
    /// Повреждённый или неподдерживаемый zip-архив.
    #[error("ошибка zip-архива: {0}")]
    Archive(#[from] zip::result::ZipError),
    /// Некорректный JSON внутри архива.
    #[error("ошибка JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Файл проекта сохранён в другой версии формата.
    #[error("неподдерживаемая версия формата проекта: {0}")]
    UnsupportedVersion(u32),
    /// Проект структурно некорректен (нет обязательных частей, дубли и т. п.).
    #[error("некорректный проект: {0}")]
    Invalid(String),
}

// --- модели файла формата ---

/// Метаданные проекта (`project.json`).
#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    /// Версия формата файла проекта.
    version: u32,
    name: String,
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    settings: Settings,
    /// Список глифов без содержимого (содержимое лежит в `glyphs/`).
    glyphs: Vec<GlyphMeta>,
    /// Список лигатур без глифов лигатур (они в `ligatures.json`).
    ligatures: Vec<LigatureMeta>,
}

/// Краткая информация о глифе в манифесте.
#[derive(Debug, Serialize, Deserialize)]
struct GlyphMeta {
    codepoint: char,
    name: String,
    advance_width: u16,
}

/// Краткая информация о лигатуре в манифесте.
#[derive(Debug, Serialize, Deserialize)]
struct LigatureMeta {
    name: String,
    components: Vec<char>,
}

/// Содержимое одного глифа (`glyphs/<КОДПУНКТ>.json`).
#[derive(Debug, Serialize, Deserialize)]
struct GlyphContent {
    elements: Vec<Element>,
}

/// Список лигатур (`ligatures.json`).
#[derive(Debug, Serialize, Deserialize)]
struct LigaturesFile {
    ligatures: Vec<LigatureEntry>,
}

/// Лигатура вместе со своим глифом.
#[derive(Debug, Serialize, Deserialize)]
struct LigatureEntry {
    name: String,
    components: Vec<char>,
    glyph: Glyph,
}

// --- публичный API ---

/// Сохраняет проект в zip-архив по указанному пути.
///
/// Запись атомарная: сначала архив пишется во временный файл рядом с целевым,
/// затем переименовывается. При ошибке старый файл остаётся нетронутым.
pub fn save_project(project: &Project, path: &Path) -> Result<(), ProjectIoError> {
    let bytes = project_to_bytes(project)?;
    write_atomic(path, &bytes)
}

/// Читает проект из zip-архива по указанному пути.
pub fn load_project(path: &Path) -> Result<Project, ProjectIoError> {
    let bytes = fs::read(path)?;
    project_from_bytes(&bytes)
}

/// Собирает проект в zip-архив в памяти.
pub fn project_to_bytes(project: &Project) -> Result<Vec<u8>, ProjectIoError> {
    let manifest = Manifest {
        version: PROJECT_FORMAT_VERSION,
        name: project.name.clone(),
        units_per_em: project.units_per_em,
        ascender: project.ascender,
        descender: project.descender,
        settings: project.settings,
        glyphs: project
            .glyphs
            .iter()
            .map(|glyph| GlyphMeta {
                codepoint: glyph.codepoint,
                name: glyph.name.clone(),
                advance_width: glyph.advance_width,
            })
            .collect(),
        ligatures: project
            .ligatures
            .iter()
            .map(|ligature| LigatureMeta {
                name: ligature.name.clone(),
                components: ligature.components.clone(),
            })
            .collect(),
    };

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    write_json_entry(&mut writer, PROJECT_MANIFEST, &manifest, options)?;

    for glyph in &project.glyphs {
        let content = GlyphContent {
            elements: glyph.elements.clone(),
        };
        let entry_name = glyph_entry_name(glyph.codepoint);
        write_json_entry(&mut writer, &entry_name, &content, options)?;
    }

    let ligatures = LigaturesFile {
        ligatures: project
            .ligatures
            .iter()
            .map(|ligature| LigatureEntry {
                name: ligature.name.clone(),
                components: ligature.components.clone(),
                glyph: ligature.glyph.clone(),
            })
            .collect(),
    };
    write_json_entry(&mut writer, LIGATURES_FILE, &ligatures, options)?;

    let cursor = writer.finish()?;
    Ok(cursor.into_inner())
}

/// Разбирает проект из zip-архива в памяти.
pub fn project_from_bytes(bytes: &[u8]) -> Result<Project, ProjectIoError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes.to_vec()))?;

    let manifest: Manifest = read_json_entry(&mut archive, PROJECT_MANIFEST)?;
    if manifest.version != PROJECT_FORMAT_VERSION {
        return Err(ProjectIoError::UnsupportedVersion(manifest.version));
    }

    let mut glyphs = Vec::with_capacity(manifest.glyphs.len());
    for meta in &manifest.glyphs {
        if glyphs
            .iter()
            .any(|glyph: &Glyph| glyph.codepoint == meta.codepoint)
        {
            return Err(ProjectIoError::Invalid(format!(
                "дублирующийся код пункта: U+{:04X}",
                meta.codepoint as u32
            )));
        }
        let entry_name = glyph_entry_name(meta.codepoint);
        let content: GlyphContent = read_json_entry(&mut archive, &entry_name)?;
        glyphs.push(Glyph {
            codepoint: meta.codepoint,
            name: meta.name.clone(),
            advance_width: meta.advance_width,
            elements: content.elements,
        });
    }

    let ligatures_file: LigaturesFile = read_json_entry(&mut archive, LIGATURES_FILE)?;
    let mut ligatures = Vec::with_capacity(ligatures_file.ligatures.len());
    for entry in ligatures_file.ligatures {
        if entry.name != entry.glyph.name {
            return Err(ProjectIoError::Invalid(format!(
                "имя лигатуры «{}» не совпадает с именем её глифа «{}»",
                entry.name, entry.glyph.name
            )));
        }
        ligatures.push(Ligature {
            name: entry.name,
            components: entry.components,
            glyph: entry.glyph,
        });
    }

    Ok(Project {
        name: manifest.name,
        units_per_em: manifest.units_per_em,
        ascender: manifest.ascender,
        descender: manifest.descender,
        glyphs,
        ligatures,
        settings: manifest.settings,
    })
}

// --- внутренние помощники ---

/// Имя файла содержимого глифа внутри архива.
fn glyph_entry_name(codepoint: char) -> String {
    format!("{GLYPHS_DIR}/{:04X}.json", codepoint as u32)
}

/// Записывает JSON-объект в архив.
fn write_json_entry<T: Serialize>(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    value: &T,
    options: SimpleFileOptions,
) -> Result<(), ProjectIoError> {
    let json = serde_json::to_vec_pretty(value)?;
    writer.start_file(name, options)?;
    writer.write_all(&json)?;
    Ok(())
}

/// Читает и разбирает JSON-объект из архива.
fn read_json_entry<T: for<'de> Deserialize<'de>>(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    name: &str,
) -> Result<T, ProjectIoError> {
    let mut file = archive.by_name(name).map_err(|error| match error {
        zip::result::ZipError::FileNotFound => {
            ProjectIoError::Invalid(format!("в архиве отсутствует файл «{name}»"))
        }
        other => ProjectIoError::Archive(other),
    })?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;
    Ok(serde_json::from_slice(&buffer)?)
}

/// Счётчик для имён временных файлов.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Пишет байты во временный файл рядом с целевым и переименовывает его.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ProjectIoError> {
    let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_name = format!(".{file_name}.tmp-{}-{counter}", std::process::id());
    let temp_path = match parent {
        Some(dir) => dir.join(temp_name),
        None => Path::new(&temp_name).to_path_buf(),
    };

    if let Err(error) = fs::write(&temp_path, bytes) {
        let _ = fs::remove_file(&temp_path);
        return Err(ProjectIoError::Io(error));
    }
    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(ProjectIoError::Io(error));
    }
    Ok(())
}
