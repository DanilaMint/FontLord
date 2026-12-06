//! Экспорт в формат WOFF 2.0 (`.woff2`).
//!
//! Формат WOFF2 отличается от WOFF тем, что все таблицы шрифта хранятся
//! в одном потоке, сжатом алгоритмом Brotli. Структура файла:
//!
//! * заголовок (48 байт): сигнатура `wOF2`, версия sfnt, размер файла,
//!   число таблиц, размеры несжатого и сжатого шрифта, версия шрифта;
//! * каталог таблиц: для каждой таблицы байт флагов, длина оригинала и
//!   (для преобразованных таблиц) длина преобразованных данных;
//! * единый поток Brotli с данными всех таблиц.
//!
//! Контуры не преобразуются: для таблиц `glyf` и `loca` в байте флагов
//! указывается версия преобразования 3 (нулевое преобразование), а для
//! остальных таблиц — версия 0.

use std::io::Cursor;

use super::plan::FontPlan;
use super::sfnt::{self, SfntTable};
use super::ttf;
use super::ExportError;

/// Сигнатура файла WOFF2.
const WOFF2_SIGNATURE: [u8; 4] = *b"wOF2";

/// Размер заголовка WOFF2.
const HEADER_SIZE: usize = 48;

/// Индекс тега, означающий «произвольный тег», записанный следом.
const UNKNOWN_TAG_INDEX: u8 = 63;

/// Версия нулевого преобразования для таблиц `glyf` и `loca`.
const NULL_TRANSFORM_VERSION: u8 = 3;

/// Список известных тегов таблиц (спецификация WOFF2, раздел «Known Table
/// Tags»). Индекс тега в списке записывается в младшие 6 бит флагов.
const KNOWN_TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

/// Собирает файл шрифта WOFF2.
pub fn build_woff2(plan: &FontPlan) -> Result<Vec<u8>, ExportError> {
    let font_bytes = ttf::build_ttf(plan)?;
    let font = sfnt::parse_sfnt(&font_bytes)?;

    // Порядок таблиц в каталоге WOFF2 — по возрастанию тегов.
    let mut tables: Vec<SfntTable> = font.tables.clone();
    tables.sort_by_key(|table| table.tag);

    let mut directory: Vec<u8> = Vec::new();
    let mut raw_data: Vec<u8> = Vec::new();
    let mut total_sfnt_size = 12 + 16 * tables.len();

    for table in &tables {
        let transform_version = if table.tag == *b"glyf" || table.tag == *b"loca" {
            NULL_TRANSFORM_VERSION
        } else {
            0
        };
        let mut flags = transform_version << 6;
        let known_index = known_tag_index(&table.tag);
        match known_index {
            Some(index) => flags |= index,
            None => {
                flags |= UNKNOWN_TAG_INDEX;
                directory.extend_from_slice(&table.tag);
            }
        }
        directory.push(flags);
        write_base128(&mut directory, table.data.len() as u32);
        raw_data.extend_from_slice(&table.data);
        total_sfnt_size += sfnt::padded_length(table.data.len());
    }

    let compressed = brotli_compress(&raw_data)?;
    let (major, minor) = font_version(&tables);

    let mut length = HEADER_SIZE + directory.len() + compressed.len();
    length = sfnt::padded_length(length);

    let mut bytes: Vec<u8> = Vec::with_capacity(length);
    bytes.extend_from_slice(&WOFF2_SIGNATURE);
    bytes.extend_from_slice(&font.flavor.to_be_bytes());
    bytes.extend_from_slice(&(length as u32).to_be_bytes());
    bytes.extend_from_slice(&(tables.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes()); // reserved
    bytes.extend_from_slice(&(total_sfnt_size as u32).to_be_bytes());
    bytes.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&major.to_be_bytes());
    bytes.extend_from_slice(&minor.to_be_bytes());
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaOffset
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaLength
    bytes.extend_from_slice(&0u32.to_be_bytes()); // metaOrigLength
    bytes.extend_from_slice(&0u32.to_be_bytes()); // privOffset
    bytes.extend_from_slice(&0u32.to_be_bytes()); // privLength
    bytes.extend_from_slice(&directory);
    bytes.extend_from_slice(&compressed);
    while bytes.len() < length {
        bytes.push(0);
    }

    Ok(bytes)
}

/// Индекс тега в списке известных тегов.
fn known_tag_index(tag: &[u8; 4]) -> Option<u8> {
    KNOWN_TAGS
        .iter()
        .position(|known| *known == tag)
        .map(|index| index as u8)
}

/// Кодирует число в формате `UIntBase128`.
fn write_base128(out: &mut Vec<u8>, value: u32) {
    if value == 0 {
        out.push(0);
        return;
    }
    let mut bytes = [0u8; 5];
    let mut count = 0;
    let mut remaining = value;
    while remaining > 0 {
        bytes[count] = (remaining & 0x7F) as u8;
        remaining >>= 7;
        count += 1;
    }
    for index in (0..count).rev() {
        let mut byte = bytes[index];
        if index > 0 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

/// Сжимает данные алгоритмом Brotli.
fn brotli_compress(data: &[u8]) -> Result<Vec<u8>, ExportError> {
    let mut output: Vec<u8> = Vec::new();
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 22,
        ..Default::default()
    };
    let mut input = Cursor::new(data);
    brotli::enc::BrotliCompress(&mut input, &mut output, &params)
        .map_err(|error| ExportError::Font(format!("сжатие Brotli не удалось: {}", error)))?;
    Ok(output)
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
