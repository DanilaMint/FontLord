//! Распаковка контейнера WOFF 2.0.
//!
//! WOFF2 хранит все таблицы шрифта в одном потоке, сжатом алгоритмом
//! brotli. Часть таблиц (`glyf`, `loca`, `hmtx`) может быть дополнительно
//! преобразована для уменьшения размера; обратное преобразование
//! выполняется в модуле [`super::glyf`].

use std::io::Read;

use read_fonts::types::Tag;

use super::glyf;
use super::ttf::TableMap;
use super::{DecompileError, DecompileFormat};

/// Сигнатура файла WOFF2: `wOF2`.
const SIGNATURE: u32 = 0x774F_4632;
/// Размер заголовка WOFF2.
const HEADER_SIZE: usize = 48;
/// Тег таблицы `glyf`.
const TAG_GLYF: u32 = 0x676C_7966;
/// Тег таблицы `loca`.
const TAG_LOCA: u32 = 0x6C6F_6361;
/// Тег таблицы `hmtx`.
const TAG_HMTX: u32 = 0x686D_7478;
/// Тег таблицы `hhea`.
const TAG_HHEA: u32 = 0x6868_6561;
/// Тег таблицы `maxp`.
const TAG_MAXP: u32 = 0x6D61_7870;

/// Известные теги таблиц (индексы 0..62 в каталоге WOFF2).
const KNOWN_TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

/// Запись каталога таблиц WOFF2.
struct Entry {
    tag: u32,
    transform_version: u8,
    data_length: usize,
    data_offset: usize,
    directory_size: usize,
}

/// Распаковывает WOFF2 в набор таблиц шрифта.
pub(crate) fn decode(bytes: &[u8]) -> Result<TableMap, DecompileError> {
    if bytes.len() < HEADER_SIZE {
        return Err(parse("файл короче заголовка WOFF2"));
    }
    if read_u32(bytes, 0) != SIGNATURE {
        return Err(parse("нет сигнатуры wOF2"));
    }
    let flavor = read_u32(bytes, 4);
    if flavor == 0x7474_6366 {
        return Err(DecompileError::UnsupportedFormat(
            "коллекции шрифтов (TTC) в WOFF2 не поддерживаются",
        ));
    }
    let length = read_u32(bytes, 8) as usize;
    if length != bytes.len() {
        return Err(parse("размер WOFF2 не совпадает с размером файла"));
    }
    let num_tables = read_u16(bytes, 12) as usize;
    let compressed_length = read_u32(bytes, 20) as usize;

    let entries = parse_directory(bytes, HEADER_SIZE, num_tables)?;
    let compressed_offset = HEADER_SIZE
        + entries
            .iter()
            .map(|entry| entry.directory_size)
            .sum::<usize>();
    let compressed_end = compressed_offset
        .checked_add(compressed_length)
        .ok_or_else(|| parse("неверная длина сжатого потока"))?;
    if compressed_end > bytes.len() {
        return Err(parse("сжатый поток выходит за пределы файла"));
    }

    let total: usize = entries.iter().map(|entry| entry.data_length).sum();
    let stream = brotli_decompress(&bytes[compressed_offset..compressed_end], total)?;
    let mut tables = TableMap::new();

    // Первым восстанавливается `glyf`: из его границ строится `hmtx`.
    let mut x_mins: Vec<i16> = Vec::new();
    let mut num_glyphs = 0usize;
    let mut glyf_data: Option<(Vec<u8>, Vec<u8>)> = None;
    for entry in &entries {
        if entry.tag == TAG_GLYF && entry.transform_version == 0 {
            let data = slice(&stream, entry.data_offset, entry.data_length)?;
            let tables = glyf::reconstruct(data)?;
            x_mins = tables.x_mins;
            num_glyphs = tables.num_glyphs as usize;
            glyf_data = Some((tables.glyf, tables.loca));
            break;
        }
    }
    if num_glyphs == 0 {
        num_glyphs = num_glyphs_from_maxp(&stream, &entries)?;
    }

    for entry in &entries {
        let data = slice(&stream, entry.data_offset, entry.data_length)?;
        let tag = Tag::new(&tag_bytes(entry.tag));
        let payload = match entry.tag {
            TAG_GLYF if entry.transform_version == 0 => glyf_data
                .as_ref()
                .map(|(glyf, _)| glyf.clone())
                .ok_or_else(|| parse("не удалось восстановить таблицу glyf"))?,
            TAG_LOCA if entry.transform_version == 0 => glyf_data
                .as_ref()
                .map(|(_, loca)| loca.clone())
                .ok_or_else(|| parse("не удалось восстановить таблицу loca"))?,
            TAG_HMTX if entry.transform_version != 0 => {
                reconstruct_hmtx(data, num_glyphs, &x_mins, &stream, &entries)?
            }
            _ => data.to_vec(),
        };
        tables.insert(tag, payload);
    }
    Ok(tables)
}

/// Разбирает каталог таблиц WOFF2.
fn parse_directory(
    bytes: &[u8],
    start: usize,
    num_tables: usize,
) -> Result<Vec<Entry>, DecompileError> {
    let mut cursor = start;
    let mut entries = Vec::with_capacity(num_tables);
    let mut data_offset = 0usize;
    for _ in 0..num_tables {
        let entry_start = cursor;
        let flags = *bytes
            .get(cursor)
            .ok_or_else(|| parse("неожиданный конец каталога таблиц"))?;
        cursor += 1;
        let tag = if flags & 0x3F == 0x3F {
            let bytes = bytes
                .get(cursor..cursor + 4)
                .ok_or_else(|| parse("неожиданный конец каталога таблиц"))?;
            cursor += 4;
            u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        } else {
            let known = KNOWN_TAGS
                .get((flags & 0x3F) as usize)
                .ok_or_else(|| parse("неизвестный тег таблицы"))?;
            u32::from_be_bytes([known[0], known[1], known[2], known[3]])
        };
        let transform_version = (flags >> 6) & 0x03;
        let original_length = read_base128(bytes, &mut cursor)? as usize;
        let transformed = if tag == TAG_GLYF || tag == TAG_LOCA {
            transform_version == 0
        } else {
            transform_version != 0
        };
        let data_length = if transformed {
            read_base128(bytes, &mut cursor)? as usize
        } else {
            original_length
        };
        if tag == TAG_LOCA && transformed && data_length != 0 {
            return Err(parse("преобразованная таблица loca должна быть пустой"));
        }
        entries.push(Entry {
            tag,
            transform_version,
            data_length,
            data_offset,
            directory_size: cursor - entry_start,
        });
        data_offset += data_length;
    }
    Ok(entries)
}

/// Читает число в кодировке UIntBase128.
fn read_base128(bytes: &[u8], cursor: &mut usize) -> Result<u32, DecompileError> {
    let mut value = 0u32;
    for index in 0..5 {
        let byte = *bytes
            .get(*cursor)
            .ok_or_else(|| parse("неожиданный конец числа"))?;
        *cursor += 1;
        if index == 0 && byte == 0x80 {
            return Err(parse("число в кодировке UIntBase128 имеет ведущие нули"));
        }
        value = (value << 7) | u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(parse("слишком длинное число в кодировке UIntBase128"))
}

/// Распаковывает поток brotli.
///
/// Размер результата известен заранее (сумма длин таблиц), поэтому
/// распаковка ограничена ожидаемым объёмом: битый файл не приведёт к
/// бесконечному расширению буфера.
fn brotli_decompress(data: &[u8], expected: usize) -> Result<Vec<u8>, DecompileError> {
    let mut decoder = brotli::Decompressor::new(data, 4096);
    let mut output = Vec::with_capacity(expected);
    std::io::Read::take(&mut decoder, expected as u64 + 1)
        .read_to_end(&mut output)
        .map_err(|error| parse(format!("не удалось распаковать поток brotli: {error}")))?;
    if output.len() != expected {
        return Err(parse("неверный размер распакованного потока"));
    }
    Ok(output)
}

/// Восстанавливает таблицу `hmtx` из преобразованной.
fn reconstruct_hmtx(
    data: &[u8],
    num_glyphs: usize,
    x_mins: &[i16],
    stream: &[u8],
    entries: &[Entry],
) -> Result<Vec<u8>, DecompileError> {
    let num_hmetrics = num_hmetrics(stream, entries)?;
    if num_hmetrics > num_glyphs || num_hmetrics == 0 {
        return Err(parse("неверное число горизонтальных метрик"));
    }
    let mut cursor = 0usize;
    let flags = *data.first().ok_or_else(|| parse("пустая таблица hmtx"))?;
    cursor += 1;
    if flags & 0xFC != 0 {
        return Err(parse("зарезервированные биты флагов hmtx установлены"));
    }
    let has_lsb = flags & 1 == 0;
    let has_left = flags & 2 == 0;
    if has_lsb && has_left {
        return Err(parse("неверные флаги преобразованной таблицы hmtx"));
    }

    let mut advances = Vec::with_capacity(num_hmetrics);
    for _ in 0..num_hmetrics {
        advances.push(read_u16_at(data, &mut cursor)?);
    }
    let mut lsbs = Vec::with_capacity(num_glyphs);
    if has_lsb {
        for _ in 0..num_hmetrics {
            lsbs.push(read_i16_at(data, &mut cursor)?);
        }
    } else {
        lsbs.extend(x_mins.iter().take(num_hmetrics).copied());
    }
    if has_left {
        for _ in 0..(num_glyphs - num_hmetrics) {
            lsbs.push(read_i16_at(data, &mut cursor)?);
        }
    } else {
        lsbs.extend(x_mins.iter().skip(num_hmetrics).copied());
    }

    let mut result = Vec::with_capacity(num_glyphs * 4);
    for (index, lsb) in lsbs
        .iter()
        .copied()
        .chain(std::iter::repeat(0))
        .take(num_glyphs)
        .enumerate()
    {
        if let Some(advance) = advances.get(index) {
            result.extend_from_slice(&advance.to_be_bytes());
        }
        result.extend_from_slice(&lsb.to_be_bytes());
    }
    Ok(result)
}

/// Число горизонтальных метрик из таблицы `hhea`.
fn num_hmetrics(stream: &[u8], entries: &[Entry]) -> Result<usize, DecompileError> {
    let entry = entries
        .iter()
        .find(|entry| entry.tag == TAG_HHEA)
        .ok_or_else(|| parse("в шрифте нет таблицы hhea"))?;
    let data = slice(stream, entry.data_offset, entry.data_length)?;
    let value = data
        .get(34..36)
        .ok_or_else(|| parse("неверный размер таблицы hhea"))?;
    Ok(u16::from_be_bytes([value[0], value[1]]) as usize)
}

/// Число глифов из таблицы `maxp`.
fn num_glyphs_from_maxp(stream: &[u8], entries: &[Entry]) -> Result<usize, DecompileError> {
    let entry = entries
        .iter()
        .find(|entry| entry.tag == TAG_MAXP)
        .ok_or_else(|| parse("в шрифте нет таблицы maxp"))?;
    let data = slice(stream, entry.data_offset, entry.data_length)?;
    let value = data
        .get(4..6)
        .ok_or_else(|| parse("неверный размер таблицы maxp"))?;
    Ok(u16::from_be_bytes([value[0], value[1]]) as usize)
}

/// Срез данных потока по таблице.
fn slice(stream: &[u8], offset: usize, length: usize) -> Result<&[u8], DecompileError> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| parse("неверное смещение таблицы"))?;
    stream
        .get(offset..end)
        .ok_or_else(|| parse("данные таблицы выходят за пределы потока"))
}

/// Тег таблицы в виде четырёх байт.
fn tag_bytes(tag: u32) -> [u8; 4] {
    tag.to_be_bytes()
}

/// Читает `u16` по позиции.
fn read_u16_at(data: &[u8], cursor: &mut usize) -> Result<u16, DecompileError> {
    let bytes = data
        .get(*cursor..*cursor + 2)
        .ok_or_else(|| parse("неожиданный конец таблицы"))?;
    *cursor += 2;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// Читает `i16` по позиции.
fn read_i16_at(data: &[u8], cursor: &mut usize) -> Result<i16, DecompileError> {
    Ok(read_u16_at(data, cursor)? as i16)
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

/// Ошибка разбора формата WOFF2.
fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(DecompileFormat::Woff2.name(), message)
}
