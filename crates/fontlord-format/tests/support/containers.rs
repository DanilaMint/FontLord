//! Сборка контейнеров WOFF, WOFF2 и EOT для тестов импорта.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::{Bbox, Point, Table, checksum};

/// Индекс тега `glyf` в списке известных тегов WOFF2.
const KNOWN_GLYF: u8 = 10;
/// Индекс тега `loca` в списке известных тегов WOFF2.
const KNOWN_LOCA: u8 = 11;

/// Известные теги WOFF2 (индексы используются в каталоге).
const KNOWN_TAGS: [&[u8; 4]; 14] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ",
];

/// Собирает контейнер WOFF 1.0 из таблиц шрифта.
pub fn build_woff(tables: &[Table]) -> Vec<u8> {
    let mut sorted: Vec<Table> = tables.to_vec();
    sorted.sort_by_key(|table| table.0);

    let mut directory = Vec::new();
    let mut body = Vec::new();
    let mut offset = 44 + sorted.len() * 20;
    for (tag, data) in &sorted {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).expect("сжатие таблицы");
        let compressed = encoder.finish().expect("сжатие таблицы");
        directory.extend_from_slice(tag);
        directory.extend_from_slice(&(offset as u32).to_be_bytes());
        directory.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_be_bytes());
        directory.extend_from_slice(&checksum(data).to_be_bytes());
        body.extend_from_slice(&compressed);
        offset += compressed.len();
    }

    let mut file = Vec::new();
    file.extend_from_slice(b"wOFF");
    push_u32(&mut file, 0x0001_0000);
    push_u32(&mut file, (44 + sorted.len() * 20 + body.len()) as u32);
    push_u16(&mut file, sorted.len() as u16);
    push_u16(&mut file, 0);
    push_u32(&mut file, 0);
    push_u16(&mut file, 1);
    push_u16(&mut file, 0);
    for _ in 0..5 {
        push_u32(&mut file, 0);
    }
    file.extend_from_slice(&directory);
    file.extend_from_slice(&body);
    file
}

/// Собирает контейнер WOFF 2.0 из таблиц шрифта.
///
/// При `transformed` таблицы `glyf` и `loca` записываются в компактном
/// виде (преобразование WOFF2), иначе — без преобразования.
pub fn build_woff2(tables: &[Table], glyphs: &[(Vec<Point>, Bbox)], transformed: bool) -> Vec<u8> {
    let mut sorted: Vec<Table> = tables.to_vec();
    sorted.sort_by_key(|table| table.0);

    let num_glyphs = sorted
        .iter()
        .find(|table| table.0 == *b"maxp")
        .map(|table| u16::from_be_bytes([table.1[4], table.1[5]]) as usize)
        .unwrap_or(0);

    let mut directory = Vec::new();
    let mut stream = Vec::new();
    for (tag, data) in &sorted {
        let known = known_index(tag);
        if *tag == *b"glyf" && transformed {
            let compact = transform_glyf(glyphs, num_glyphs);
            push_u8(&mut directory, KNOWN_GLYF);
            directory.extend_from_slice(&pack_base128(data.len() as u32));
            directory.extend_from_slice(&pack_base128(compact.len() as u32));
            stream.extend_from_slice(&compact);
            continue;
        }
        if *tag == *b"loca" && transformed {
            push_u8(&mut directory, KNOWN_LOCA);
            directory.extend_from_slice(&pack_base128(data.len() as u32));
            directory.extend_from_slice(&pack_base128(0));
            continue;
        }
        let version: u8 = if *tag == *b"glyf" || *tag == *b"loca" {
            3
        } else {
            0
        };
        if known == 63 {
            push_u8(&mut directory, 63 | (version << 6));
            directory.extend_from_slice(tag);
        } else {
            push_u8(&mut directory, known | (version << 6));
        }
        directory.extend_from_slice(&pack_base128(data.len() as u32));
        stream.extend_from_slice(data);
    }

    let compressed = brotli_compress(&stream);
    let mut file = Vec::new();
    file.extend_from_slice(b"wOF2");
    push_u32(&mut file, 0x0001_0000);
    push_u32(&mut file, 0);
    push_u16(&mut file, sorted.len() as u16);
    push_u16(&mut file, 0);
    push_u32(&mut file, 0);
    push_u32(&mut file, compressed.len() as u32);
    push_u16(&mut file, 1);
    push_u16(&mut file, 0);
    for _ in 0..5 {
        push_u32(&mut file, 0);
    }
    file.extend_from_slice(&directory);
    file.extend_from_slice(&compressed);
    while !file.len().is_multiple_of(4) {
        file.push(0);
    }
    let length = file.len() as u32;
    file[8..12].copy_from_slice(&length.to_be_bytes());
    file
}

/// Индекс известного тега в каталоге WOFF2.
fn known_index(tag: &[u8; 4]) -> u8 {
    KNOWN_TAGS
        .iter()
        .position(|known| *known == tag)
        .map(|index| index as u8)
        .unwrap_or(63)
}

/// Кодирует число в формате UIntBase128.
fn pack_base128(value: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut rest = value;
    loop {
        let mut byte = (rest & 0x7F) as u8;
        rest >>= 7;
        if rest != 0 {
            byte |= 0x80;
        }
        bytes.push(byte);
        if rest == 0 {
            break;
        }
    }
    bytes.reverse();
    bytes
}

/// Кодирует значение в формате 255UInt16.
fn pack_255(value: u16) -> Vec<u8> {
    if value < 253 {
        vec![value as u8]
    } else if value < 506 {
        vec![255, (value - 253) as u8]
    } else if value < 762 {
        vec![254, (value - 506) as u8]
    } else {
        let mut bytes = vec![253];
        bytes.extend_from_slice(&value.to_be_bytes());
        bytes
    }
}

/// Кодирует точки глифа в тройки координат WOFF2.
fn encode_triplets(points: &[Point], flags: &mut Vec<u8>, triplets: &mut Vec<u8>) {
    let (mut last_x, mut last_y) = (0i32, 0i32);
    for &(x, y, on_curve) in points {
        let dx = x as i32 - last_x;
        let dy = y as i32 - last_y;
        let abs_x = dx.abs();
        let abs_y = dy.abs();
        let on_curve_bit = if on_curve { 0 } else { 128 };
        let x_sign = if dx < 0 { 0 } else { 1 };
        let y_sign = if dy < 0 { 0 } else { 1 };
        let signs = x_sign + 2 * y_sign;
        if dx == 0 && abs_y < 1280 {
            flags.push(on_curve_bit + ((abs_y & 0xf00) >> 7) as u8 + y_sign);
            triplets.push((abs_y & 0xff) as u8);
        } else if dy == 0 && abs_x < 1280 {
            flags.push(on_curve_bit + 10 + ((abs_x & 0xf00) >> 7) as u8 + x_sign);
            triplets.push((abs_x & 0xff) as u8);
        } else if abs_x < 65 && abs_y < 65 {
            flags.push(
                on_curve_bit
                    + 20
                    + ((abs_x - 1) & 0x30) as u8
                    + (((abs_y - 1) & 0x30) >> 2) as u8
                    + signs,
            );
            triplets.push(((((abs_x - 1) & 0xf) << 4) | ((abs_y - 1) & 0xf)) as u8);
        } else if abs_x < 769 && abs_y < 769 {
            flags.push(
                on_curve_bit
                    + 84
                    + 12 * (((abs_x - 1) & 0x300) >> 8) as u8
                    + (((abs_y - 1) & 0x300) >> 6) as u8
                    + signs,
            );
            triplets.push(((abs_x - 1) & 0xff) as u8);
            triplets.push(((abs_y - 1) & 0xff) as u8);
        } else if abs_x < 4096 && abs_y < 4096 {
            flags.push(on_curve_bit + 120 + signs);
            triplets.push((abs_x >> 4) as u8);
            triplets.push((((abs_x & 0xf) << 4) | (abs_y >> 8)) as u8);
            triplets.push((abs_y & 0xff) as u8);
        } else {
            flags.push(on_curve_bit + 124 + signs);
            triplets.push((abs_x >> 8) as u8);
            triplets.push((abs_x & 0xff) as u8);
            triplets.push((abs_y >> 8) as u8);
            triplets.push((abs_y & 0xff) as u8);
        }
        last_x = x as i32;
        last_y = y as i32;
    }
}

/// Кодирует таблицу `glyf` в компактный формат WOFF2.
fn transform_glyf(glyphs: &[(Vec<Point>, Bbox)], num_glyphs: usize) -> Vec<u8> {
    let mut contour_stream = Vec::new();
    let mut points_stream = Vec::new();
    let mut flag_stream = Vec::new();
    let mut glyph_stream = Vec::new();
    let mut bbox_stream = Vec::new();

    contour_stream.extend_from_slice(&0i16.to_be_bytes());
    for (points, bbox) in glyphs {
        contour_stream.extend_from_slice(&1i16.to_be_bytes());
        points_stream.extend_from_slice(&pack_255(points.len() as u16));
        encode_triplets(points, &mut flag_stream, &mut glyph_stream);
        glyph_stream.extend_from_slice(&pack_255(0));
        for value in bbox {
            bbox_stream.extend_from_slice(&value.to_be_bytes());
        }
    }

    let bitmap_size = ((num_glyphs + 31) >> 5) << 2;
    let mut bitmap = vec![0u8; bitmap_size];
    for index in 1..=glyphs.len() {
        bitmap[index >> 3] |= 0x80 >> (index & 7);
    }

    let mut file = Vec::new();
    push_u16(&mut file, 0);
    push_u16(&mut file, 0);
    push_u16(&mut file, num_glyphs as u16);
    push_u16(&mut file, 0);
    push_u32(&mut file, contour_stream.len() as u32);
    push_u32(&mut file, points_stream.len() as u32);
    push_u32(&mut file, flag_stream.len() as u32);
    push_u32(&mut file, glyph_stream.len() as u32);
    push_u32(&mut file, 0);
    push_u32(&mut file, (bitmap.len() + bbox_stream.len()) as u32);
    push_u32(&mut file, 0);
    file.extend_from_slice(&contour_stream);
    file.extend_from_slice(&points_stream);
    file.extend_from_slice(&flag_stream);
    file.extend_from_slice(&glyph_stream);
    file.extend_from_slice(&bitmap);
    file.extend_from_slice(&bbox_stream);
    file
}

/// Сжимает данные алгоритмом brotli.
fn brotli_compress(data: &[u8]) -> Vec<u8> {
    let mut writer = brotli::CompressorWriter::new(Vec::new(), 4096, 11, 22);
    writer.write_all(data).expect("сжатие brotli");
    writer.flush().expect("сжатие brotli");
    writer.into_inner()
}

/// Собирает контейнер EOT (версия 0x00020002) со вложенным sfnt.
pub fn build_eot(sfnt: &[u8]) -> Vec<u8> {
    build_eot_version(sfnt, 0x0002_0002)
}

/// Собирает контейнер EOT заданной версии со вложенным sfnt.
pub fn build_eot_version(sfnt: &[u8], version: u32) -> Vec<u8> {
    let mut file = Vec::new();
    push_u32_le(&mut file, 0);
    push_u32_le(&mut file, sfnt.len() as u32);
    push_u32_le(&mut file, version);
    push_u32_le(&mut file, 0);
    file.extend_from_slice(&[2, 0, 5, 0, 0, 0, 0, 0, 0, 0]);
    push_u8(&mut file, 1);
    push_u8(&mut file, 0);
    push_u32_le(&mut file, 400);
    push_u16_le(&mut file, 0);
    push_u16_le(&mut file, 0x504C);
    // Диапазоны Unicode и кодовых страниц: в версии 1.0 их на 8 байт меньше.
    let ranges = if version == 0x0001_0000 { 4 } else { 6 };
    for _ in 0..ranges {
        push_u32_le(&mut file, 0);
    }
    push_u32_le(&mut file, 0);
    for _ in 0..4 {
        push_u32_le(&mut file, 0);
    }
    for name in [
        "FontLord Test",
        "Regular",
        "Version 1.000",
        "FontLord Test Regular",
    ] {
        push_u16_le(&mut file, 0);
        push_u16_le(&mut file, (name.len() * 2) as u16);
        for unit in name.encode_utf16() {
            push_u16_le(&mut file, unit);
        }
    }
    if version >= 0x0002_0001 {
        // RootString (пустой).
        push_u16_le(&mut file, 0);
        push_u16_le(&mut file, 0);
    }
    if version == 0x0002_0002 {
        // Контрольная сумма RootString и блок EUDC.
        push_u32_le(&mut file, 0x5047_5342);
        push_u32_le(&mut file, 0);
        push_u16_le(&mut file, 0);
        push_u16_le(&mut file, 0);
        push_u32_le(&mut file, 0);
        push_u32_le(&mut file, 0);
    }
    file.extend_from_slice(sfnt);
    let size = file.len() as u32;
    file[0..4].copy_from_slice(&size.to_le_bytes());
    file
}

/// Записывает `u8` в конец буфера.
fn push_u8(data: &mut Vec<u8>, value: u8) {
    data.push(value);
}

/// Записывает `u16` в конец буфера.
fn push_u16(data: &mut Vec<u8>, value: u16) {
    data.extend_from_slice(&value.to_be_bytes());
}

/// Записывает `u32` в конец буфера.
fn push_u32(data: &mut Vec<u8>, value: u32) {
    data.extend_from_slice(&value.to_be_bytes());
}

/// Записывает `u16` в формате little-endian.
fn push_u16_le(data: &mut Vec<u8>, value: u16) {
    data.extend_from_slice(&value.to_le_bytes());
}

/// Записывает `u32` в формате little-endian.
fn push_u32_le(data: &mut Vec<u8>, value: u32) {
    data.extend_from_slice(&value.to_le_bytes());
}
