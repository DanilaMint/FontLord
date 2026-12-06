//! Распаковка контейнера WOFF 1.0.
//!
//! WOFF хранит те же таблицы sfnt, что и TTF/OTF, но каждая таблица может
//! быть сжата алгоритмом zlib. После распаковки получается набор таблиц,
//! который импортируется как обычный sfnt.

use std::io::Read;

use flate2::read::ZlibDecoder;
use read_fonts::types::Tag;

use super::ttf::TableMap;
use super::{DecompileError, DecompileFormat};

/// Сигнатура файла WOFF: `wOFF`.
const SIGNATURE: u32 = 0x774F_4646;
/// Размер заголовка WOFF.
const HEADER_SIZE: usize = 44;
/// Размер записи каталога таблиц.
const ENTRY_SIZE: usize = 20;

/// Распаковывает WOFF в набор таблиц шрифта.
pub(crate) fn decode(bytes: &[u8]) -> Result<TableMap, DecompileError> {
    if bytes.len() < HEADER_SIZE {
        return Err(parse("файл короче заголовка WOFF"));
    }
    if read_u32(bytes, 0) != SIGNATURE {
        return Err(parse("нет сигнатуры wOFF"));
    }
    let num_tables = read_u16(bytes, 12) as usize;
    let directory_size = num_tables
        .checked_mul(ENTRY_SIZE)
        .ok_or_else(|| parse("слишком много таблиц"))?;
    let directory_end = HEADER_SIZE
        .checked_add(directory_size)
        .ok_or_else(|| parse("неверный каталог таблиц"))?;
    if directory_end > bytes.len() {
        return Err(parse("каталог таблиц выходит за пределы файла"));
    }

    let mut tables = TableMap::new();
    for index in 0..num_tables {
        let base = HEADER_SIZE + index * ENTRY_SIZE;
        let tag_bytes: [u8; 4] = bytes[base..base + 4].try_into().unwrap_or([0; 4]);
        let tag = Tag::new(&tag_bytes);
        let offset = read_u32(bytes, base + 4) as usize;
        let compressed_length = read_u32(bytes, base + 8) as usize;
        let original_length = read_u32(bytes, base + 12) as usize;
        let data = read_table_data(bytes, offset, compressed_length, original_length)?;
        tables.insert(tag, data);
    }
    Ok(tables)
}

/// Читает и при необходимости распаковывает данные одной таблицы.
fn read_table_data(
    bytes: &[u8],
    offset: usize,
    compressed_length: usize,
    original_length: usize,
) -> Result<Vec<u8>, DecompileError> {
    let end = offset
        .checked_add(compressed_length)
        .ok_or_else(|| parse("неверное смещение таблицы"))?;
    if end > bytes.len() {
        return Err(parse("данные таблицы выходят за пределы файла"));
    }
    let raw = &bytes[offset..end];
    if compressed_length == original_length {
        return Ok(raw.to_vec());
    }
    let mut decoder = ZlibDecoder::new(raw);
    let mut data = Vec::with_capacity(original_length);
    decoder
        .read_to_end(&mut data)
        .map_err(|error| parse(format!("не удалось распаковать таблицу: {error}")))?;
    if data.len() != original_length {
        return Err(parse("распакованная таблица имеет неверную длину"));
    }
    Ok(data)
}

/// Ошибка разбора формата WOFF.
fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(DecompileFormat::Woff.name(), message)
}

/// Читает `u16` в формате big-endian.
fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

/// Читает `u32` в формате big-endian.
fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}
