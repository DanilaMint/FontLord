//! Разбор контейнера sfnt: чтение каталога таблиц и вычисление контрольных
//! сумм. Используется писателями WOFF, WOFF2 и EOT, которые упаковывают уже
//! собранный шрифт TrueType.

use super::ExportError;

/// Таблица шрифта, извлечённая из контейнера sfnt.
#[derive(Clone, Debug)]
pub struct SfntTable {
    /// Четырёхсимвольный тег таблицы.
    pub tag: [u8; 4],
    /// Содержимое таблицы.
    pub data: Vec<u8>,
    /// Контрольная сумма оригинальной таблицы.
    pub checksum: u32,
}

/// Каталог таблиц sfnt.
pub struct SfntFile {
    /// Версия sfnt (`0x00010000` для TrueType, `OTTO` для OpenType).
    pub flavor: u32,
    /// Таблицы в порядке каталога.
    pub tables: Vec<SfntTable>,
}

/// Разбирает контейнер sfnt.
pub fn parse_sfnt(bytes: &[u8]) -> Result<SfntFile, ExportError> {
    if bytes.len() < 12 {
        return Err(ExportError::Font(
            "файл шрифта слишком короткий".to_string(),
        ));
    }
    let flavor = read_u32(bytes, 0);
    let num_tables = read_u16(bytes, 4) as usize;
    let mut tables = Vec::with_capacity(num_tables);
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > bytes.len() {
            return Err(ExportError::Font(
                "каталог таблиц шрифта повреждён".to_string(),
            ));
        }
        let mut tag = [0u8; 4];
        tag.copy_from_slice(&bytes[record..record + 4]);
        let checksum = read_u32(bytes, record + 4);
        let offset = read_u32(bytes, record + 8) as usize;
        let length = read_u32(bytes, record + 12) as usize;
        let end = offset.checked_add(length).ok_or_else(|| {
            ExportError::Font("смещение таблицы выходит за границы файла".to_string())
        })?;
        if end > bytes.len() {
            return Err(ExportError::Font(
                "таблица шрифта выходит за границы файла".to_string(),
            ));
        }
        tables.push(SfntTable {
            tag,
            data: bytes[offset..end].to_vec(),
            checksum,
        });
    }
    Ok(SfntFile { flavor, tables })
}

/// Читает `u32` из начала буфера в порядке big-endian.
fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Читает `u16` из буфера в порядке big-endian.
fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

/// Контрольная сумма таблицы: сумма `u32` big-endian с дополнением до 4 байт.
pub fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut index = 0;
    while index < data.len() {
        let mut chunk = [0u8; 4];
        let end = (index + 4).min(data.len());
        chunk[..end - index].copy_from_slice(&data[index..end]);
        sum = sum.wrapping_add(u32::from_be_bytes(chunk));
        index += 4;
    }
    sum
}

/// Размер таблицы с дополнением до кратного 4.
pub fn padded_length(length: usize) -> usize {
    (length + 3) & !3
}
