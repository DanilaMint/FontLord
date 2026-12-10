//! Вспомогательные средства для тестов импорта шрифтов.
//!
//! Тестовый шрифт собирается прямо в тестах: минимальный TTF с тремя
//! глифами (пустой, прямоугольник, треугольник) и таблицей `cmp`.
//! Из тех же таблиц собираются контейнеры WOFF, WOFF2 и EOT.

#![allow(dead_code)]

pub mod containers;
pub mod rng;

/// Таблица шрифта: четырёхбайтовый тег и содержимое.
pub type Table = ([u8; 4], Vec<u8>);

/// Точка контура глифа: координаты и признак «on-curve».
pub type Point = (i16, i16, bool);

/// Границы глифа: `xMin`, `yMin`, `xMax`, `yMax`.
pub type Bbox = [i16; 4];

/// Контуры глифов тестового шрифта: прямоугольник и треугольник.
///
/// У второго глифа есть внекривая точка — она проверяет перевод
/// квадратичных кривых в кубические.
pub fn test_glyphs() -> Vec<(Vec<Point>, Bbox)> {
    let rectangle = [
        (0, 0, true),
        (500, 0, true),
        (500, 700, true),
        (0, 700, true),
    ];
    // Второй глиф содержит внекривую точку: кривая будет квадратичной.
    let triangle = [
        (0, 0, true),
        (300, -150, false),
        (600, 0, true),
        (300, 700, true),
    ];
    vec![
        (rectangle.to_vec(), [0, 0, 500, 700]),
        (triangle.to_vec(), [0, -150, 600, 700]),
    ]
}

/// Таблицы тестового шрифта.
pub fn test_tables() -> Vec<Table> {
    let glyphs: Vec<(Vec<Point>, Bbox)> = test_glyphs();
    let (glyf, loca) = build_glyf(&glyphs);
    vec![
        (b"head".as_slice().try_into().unwrap(), head_table()),
        (b"hhea".as_slice().try_into().unwrap(), hhea_table()),
        (b"maxp".as_slice().try_into().unwrap(), maxp_table()),
        (b"hmtx".as_slice().try_into().unwrap(), hmtx_table()),
        (b"cmap".as_slice().try_into().unwrap(), cmap_table()),
        (b"glyf".as_slice().try_into().unwrap(), glyf),
        (b"loca".as_slice().try_into().unwrap(), loca),
    ]
}

/// Собирает sfnt-файл из набора таблиц.
pub fn build_sfnt(tables: &[Table]) -> Vec<u8> {
    let mut sorted: Vec<Table> = tables.to_vec();
    sorted.sort_by_key(|table| table.0);
    let count = sorted.len();
    let mut header = Vec::new();
    header.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    header.extend_from_slice(&(count as u16).to_be_bytes());
    let entry_selector = (count as u32).ilog2();
    let search_range = 16 * (1 << entry_selector);
    header.extend_from_slice(&(search_range as u16).to_be_bytes());
    header.extend_from_slice(&(entry_selector as u16).to_be_bytes());
    header.extend_from_slice(&((count as u16 * 16 - search_range as u16).to_be_bytes()));

    let mut records = Vec::new();
    let mut body = Vec::new();
    let mut offset = 12 + count * 16;
    for (tag, data) in &sorted {
        let mut padded = data.clone();
        while !padded.len().is_multiple_of(4) {
            padded.push(0);
        }
        records.extend_from_slice(tag);
        records.extend_from_slice(&checksum(data).to_be_bytes());
        records.extend_from_slice(&(offset as u32).to_be_bytes());
        records.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(&padded);
        offset += padded.len();
    }
    let mut font = header;
    font.extend_from_slice(&records);
    font.extend_from_slice(&body);

    // Контрольная сумма файла и поправка в таблице `head`.
    let head_offset = find_table_offset(&sorted, b"head");
    if let Some(position) = head_offset {
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&font));
        let start = position + 8;
        font[start..start + 4].copy_from_slice(&adjustment.to_be_bytes());
    }
    font
}

/// Смещение таблицы `head` в собранном файле.
fn find_table_offset(tables: &[Table], tag: &[u8; 4]) -> Option<usize> {
    let mut sorted: Vec<&Table> = tables.iter().collect();
    sorted.sort_by_key(|table| table.0);
    let index = sorted.iter().position(|table| table.0 == *tag)?;
    let mut offset = 12 + sorted.len() * 16;
    for table in sorted.iter().take(index) {
        offset += table.1.len().div_ceil(4) * 4;
    }
    Some(offset)
}

/// Контрольная сумма таблицы (сумма 32-битных слов).
pub fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(word));
    }
    sum
}

/// Таблица `head`.
fn head_table() -> Vec<u8> {
    let mut table = vec![0u8; 54];
    write_u32(&mut table, 0, 0x0001_0000);
    write_u32(&mut table, 4, 0x0001_0000);
    write_u32(&mut table, 12, 0x5F0F_3CF5);
    write_u16(&mut table, 16, 0x000B);
    write_u16(&mut table, 18, 1000);
    write_i16(&mut table, 36, 0);
    write_i16(&mut table, 38, 0);
    write_i16(&mut table, 40, 600);
    write_i16(&mut table, 42, 700);
    write_u16(&mut table, 44, 0);
    write_u16(&mut table, 46, 8);
    write_i16(&mut table, 48, 2);
    write_i16(&mut table, 50, 0);
    write_i16(&mut table, 52, 0);
    table
}

/// Таблица `hhea`.
fn hhea_table() -> Vec<u8> {
    let mut table = vec![0u8; 36];
    write_u32(&mut table, 0, 0x0001_0000);
    write_i16(&mut table, 4, 800);
    write_i16(&mut table, 6, -200);
    write_i16(&mut table, 8, 0);
    write_u16(&mut table, 10, 1000);
    write_i16(&mut table, 16, 700);
    write_i16(&mut table, 18, 1);
    write_u16(&mut table, 34, 3);
    table
}

/// Таблица `maxp`.
fn maxp_table() -> Vec<u8> {
    let mut table = vec![0u8; 32];
    write_u32(&mut table, 0, 0x0001_0000);
    write_u16(&mut table, 4, 3);
    write_u16(&mut table, 6, 4);
    write_u16(&mut table, 8, 1);
    table
}

/// Таблица `hmtx`: три записи с шириной и левым отступом.
fn hmtx_table() -> Vec<u8> {
    let mut table = Vec::new();
    for (advance, bearing) in [(500u16, 0i16), (600, 0), (650, 0)] {
        table.extend_from_slice(&advance.to_be_bytes());
        table.extend_from_slice(&bearing.to_be_bytes());
    }
    table
}

/// Таблица `cmap` (подтаблица формата 4, кодировка 3:1).
fn cmap_table() -> Vec<u8> {
    let segments: [(u16, u16); 2] = [(0x41, 1), (0x42, 2)];
    let seg_count = segments.len() + 1;
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&4u16.to_be_bytes());
    subtable.extend_from_slice(&((16 + seg_count * 8) as u16).to_be_bytes());
    subtable.extend_from_slice(&0u16.to_be_bytes());
    subtable.extend_from_slice(&((seg_count * 2) as u16).to_be_bytes());
    subtable.extend_from_slice(&4u16.to_be_bytes());
    subtable.extend_from_slice(&1u16.to_be_bytes());
    subtable.extend_from_slice(&((seg_count * 2 - 4) as u16).to_be_bytes());
    for (code, _) in segments {
        subtable.extend_from_slice(&code.to_be_bytes());
    }
    subtable.extend_from_slice(&0xFFFFu16.to_be_bytes());
    subtable.extend_from_slice(&0u16.to_be_bytes());
    for (code, _) in segments {
        subtable.extend_from_slice(&code.to_be_bytes());
    }
    subtable.extend_from_slice(&0xFFFFu16.to_be_bytes());
    for (code, glyph) in segments {
        subtable.extend_from_slice(&(glyph.wrapping_sub(code)).to_be_bytes());
    }
    subtable.extend_from_slice(&1u16.to_be_bytes());
    for _ in 0..3 {
        subtable.extend_from_slice(&0u16.to_be_bytes());
    }

    let mut table = Vec::new();
    table.extend_from_slice(&0u16.to_be_bytes());
    table.extend_from_slice(&1u16.to_be_bytes());
    table.extend_from_slice(&3u16.to_be_bytes());
    table.extend_from_slice(&1u16.to_be_bytes());
    table.extend_from_slice(&12u32.to_be_bytes());
    table.extend_from_slice(&subtable);
    table
}

/// Таблицы `glyf` и `loca` для двух глифов с контурами.
fn build_glyf(glyphs: &[(Vec<Point>, Bbox)]) -> (Vec<u8>, Vec<u8>) {
    let mut glyf = Vec::new();
    // Первый глиф (.notdef) пустой: две одинаковые границы.
    let mut offsets = vec![0u32, 0u32];
    for (points, bbox) in glyphs {
        glyf.extend_from_slice(&encode_glyph(points, *bbox));
        while !glyf.len().is_multiple_of(4) {
            glyf.push(0);
        }
        offsets.push(glyf.len() as u32);
    }

    let mut loca = Vec::new();
    for offset in offsets {
        loca.extend_from_slice(&((offset / 2) as u16).to_be_bytes());
    }
    (glyf, loca)
}

/// Кодирует простой глиф в формате таблицы `glyf`.
pub fn encode_glyph(points: &[Point], bbox: Bbox) -> Vec<u8> {
    let mut record = Vec::new();
    record.extend_from_slice(&1i16.to_be_bytes());
    for value in bbox {
        record.extend_from_slice(&value.to_be_bytes());
    }
    record.extend_from_slice(&((points.len() - 1) as u16).to_be_bytes());
    record.extend_from_slice(&0u16.to_be_bytes());

    let mut flags = Vec::new();
    let mut x_data = Vec::new();
    let mut y_data = Vec::new();
    let (mut last_x, mut last_y) = (0i32, 0i32);
    for &(x, y, on_curve) in points {
        let dx = x as i32 - last_x;
        let dy = y as i32 - last_y;
        let mut flag = if on_curve { 0x01u8 } else { 0x00u8 };
        if dx == 0 {
            flag |= 0x10;
        } else if (-256..256).contains(&dx) {
            flag |= 0x02;
            if dx > 0 {
                flag |= 0x10;
            }
            x_data.push(dx.unsigned_abs() as u8);
        } else {
            x_data.extend_from_slice(&(dx as i16).to_be_bytes());
        }
        if dy == 0 {
            flag |= 0x20;
        } else if (-256..256).contains(&dy) {
            flag |= 0x04;
            if dy > 0 {
                flag |= 0x20;
            }
            y_data.push(dy.unsigned_abs() as u8);
        } else {
            y_data.extend_from_slice(&(dy as i16).to_be_bytes());
        }
        flags.push(flag);
        last_x = x as i32;
        last_y = y as i32;
    }
    record.extend_from_slice(&flags);
    record.extend_from_slice(&x_data);
    record.extend_from_slice(&y_data);
    record
}

/// Записывает `u16` в таблицу.
pub fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

/// Записывает `i16` в таблицу.
pub fn write_i16(data: &mut [u8], offset: usize, value: i16) {
    write_u16(data, offset, value as u16);
}

/// Записывает `u32` в таблицу.
pub fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}
