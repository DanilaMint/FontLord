//! Экспорт в формат WOFF 1.0 (`.woff`).
//!
//! Формат WOFF — это контейнер со сжатыми (zlib) таблицами шрифта.
//! Структура файла:
//!
//! * заголовок (44 байта): сигнатура `wOFF`, версия sfnt, размер файла,
//!   число таблиц, размер несжатого шрифта, версия шрифта и смещения
//!   блоков метаданных и приватных данных;
//! * каталог таблиц (по 20 байт на таблицу): тег, смещение данных,
//!   длина сжатых и оригинальных данных, контрольная сумма;
//! * данные таблиц, выровненные по 4 байта.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::ExportError;
use super::plan::FontPlan;
use super::sfnt::{self, SfntTable};
use super::ttf;

/// Сигнатура файла WOFF.
const WOFF_SIGNATURE: [u8; 4] = *b"wOFF";

/// Размер заголовка WOFF.
const HEADER_SIZE: usize = 44;

/// Размер записи каталога таблиц.
const DIRECTORY_ENTRY_SIZE: usize = 20;

/// Собирает файл шрифта WOFF.
pub fn build_woff(plan: &FontPlan) -> Result<Vec<u8>, ExportError> {
    let font_bytes = ttf::build_ttf(plan)?;
    let font = sfnt::parse_sfnt(&font_bytes)?;

    let directory_size = DIRECTORY_ENTRY_SIZE * font.tables.len();
    let mut data_offset = HEADER_SIZE + directory_size;
    let mut entries: Vec<(SfntTable, Vec<u8>, usize)> = Vec::with_capacity(font.tables.len());
    let mut total_sfnt_size = 12 + 16 * font.tables.len();

    for table in &font.tables {
        let compressed = compress(&table.data);
        let stored = if compressed.len() < table.data.len() {
            compressed
        } else {
            table.data.clone()
        };
        total_sfnt_size += sfnt::padded_length(table.data.len());
        let stored_length = stored.len();
        entries.push((table.clone(), stored, data_offset));
        data_offset += sfnt::padded_length(stored_length);
    }

    let (major, minor) = font_version(&font.tables);
    let mut bytes: Vec<u8> = Vec::with_capacity(data_offset);
    bytes.extend_from_slice(&WOFF_SIGNATURE);
    bytes.extend_from_slice(&font.flavor.to_be_bytes());
    bytes.extend_from_slice(&(data_offset as u32).to_be_bytes());
    bytes.extend_from_slice(&(font.tables.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes()); // reserved
    bytes.extend_from_slice(&(total_sfnt_size as u32).to_be_bytes());
    bytes.extend_from_slice(&major.to_be_bytes());
    bytes.extend_from_slice(&minor.to_be_bytes());
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaOffset
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaLength
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaOrigLength
    bytes.extend_from_slice(&0u32.to_be_bytes()); // privOffset
    bytes.extend_from_slice(&0u32.to_be_bytes()); // privLength

    for (table, stored, offset) in &entries {
        bytes.extend_from_slice(&table.tag);
        bytes.extend_from_slice(&(*offset as u32).to_be_bytes());
        bytes.extend_from_slice(&(stored.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&(table.data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&table.checksum.to_be_bytes());
    }

    for (_, stored, _) in &entries {
        bytes.extend_from_slice(stored);
        let padding = sfnt::padded_length(stored.len()) - stored.len();
        bytes.extend(std::iter::repeat_n(0u8, padding));
    }

    Ok(bytes)
}

/// Сжимает данные таблицы с помощью zlib.
fn compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    if encoder.write_all(data).is_err() {
        return data.to_vec();
    }
    match encoder.finish() {
        Ok(compressed) => compressed,
        Err(_) => data.to_vec(),
    }
}

/// Версия шрифта из таблицы `head` (старшая и младшая части `fontRevision`).
fn font_version(tables: &[SfntTable]) -> (u16, u16) {
    let Some(head) = tables.iter().find(|table| table.tag == *b"head") else {
        return (1, 0);
    };
    if head.data.len() < 8 {
        return (1, 0);
    }
    let major = u16::from_be_bytes([head.data[4], head.data[5]]);
    let minor = u16::from_be_bytes([head.data[6], head.data[7]]);
    (major, minor)
}
