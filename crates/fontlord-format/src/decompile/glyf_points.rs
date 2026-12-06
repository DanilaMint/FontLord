//! Точки контура и кодирование координат в формате WOFF2.

use super::DecompileError;

/// Точка контура.
pub(crate) struct Point {
    x: i32,
    y: i32,
    on_curve: bool,
}

/// Границы глифа, вычисленные по точкам.
pub(crate) fn compute_bbox(points: &[Point]) -> [i16; 4] {
    let mut bbox = [0i16; 4];
    let Some(first) = points.first() else {
        return bbox;
    };
    let (mut min_x, mut max_x) = (first.x, first.x);
    let (mut min_y, mut max_y) = (first.y, first.y);
    for point in points {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    bbox = [
        min_x as i16,
        min_y as i16,
        max_x as i16,
        max_y as i16,
    ];
    bbox
}

/// Кодирует точки контура в формат таблицы `glyf`.
pub(crate) fn encode_points(points: &[Point], overlap: bool) -> (Vec<u8>, (Vec<u8>, Vec<u8>)) {
    let mut flags = Vec::with_capacity(points.len());
    let mut x_data = Vec::with_capacity(points.len());
    let mut y_data = Vec::with_capacity(points.len());
    let (mut last_x, mut last_y) = (0i32, 0i32);
    for (index, point) in points.iter().enumerate() {
        let mut flag = if point.on_curve { 1 } else { 0 };
        if overlap && index == 0 {
            flag |= 0x40;
        }
        let dx = point.x - last_x;
        let dy = point.y - last_y;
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
        last_x = point.x;
        last_y = point.y;
    }
    (flags, (x_data, y_data))
}

/// Знак значения по младшему биту флага.
fn with_sign(flag: u8, value: i32) -> i32 {
    if flag & 1 != 0 {
        value
    } else {
        -value
    }
}

/// Разбирает тройки координат (триплет-кодирование WOFF2).
pub(crate) fn decode_triplets(
    flags: &[u8],
    data: &[u8],
) -> Result<(Vec<Point>, usize), DecompileError> {
    let mut points = Vec::with_capacity(flags.len());
    let mut cursor = 0usize;
    let (mut x, mut y) = (0i32, 0i32);
    for raw_flag in flags {
        let flag = *raw_flag & 0x7f;
        let on_curve = *raw_flag & 0x80 == 0;
        let byte_count = match flag {
            0..=83 => 1,
            84..=119 => 2,
            120..=123 => 3,
            _ => 4,
        };
        let bytes = data
            .get(cursor..cursor + byte_count)
            .ok_or_else(|| parse("неожиданный конец данных координат"))?;
        let (dx, dy) = match flag {
            0..=9 => (0, with_sign(flag, ((flag as i32 & 14) << 7) + bytes[0] as i32)),
            10..=19 => (
                with_sign(flag, (((flag as i32 - 10) & 14) << 7) + bytes[0] as i32),
                0,
            ),
            20..=83 => {
                let base = flag as i32 - 20;
                let low = bytes[0] as i32;
                (
                    with_sign(flag, 1 + (base & 0x30) + (low >> 4)),
                    with_sign(flag >> 1, 1 + ((base & 0x0c) << 2) + (low & 0x0f)),
                )
            }
            84..=119 => {
                let base = flag as i32 - 84;
                (
                    with_sign(flag, 1 + ((base / 12) << 8) + bytes[0] as i32),
                    with_sign(flag >> 1, 1 + (((base % 12) >> 2) << 8) + bytes[1] as i32),
                )
            }
            120..=123 => {
                let second = bytes[1] as i32;
                (
                    with_sign(flag, ((bytes[0] as i32) << 4) + (second >> 4)),
                    with_sign(flag >> 1, ((second & 0x0f) << 8) + bytes[2] as i32),
                )
            }
            _ => (
                with_sign(flag, ((bytes[0] as i32) << 8) + bytes[1] as i32),
                with_sign(flag >> 1, ((bytes[2] as i32) << 8) + bytes[3] as i32),
            ),
        };
        cursor += byte_count;
        x += dx;
        y += dy;
        points.push(Point { x, y, on_curve });
    }
    Ok((points, cursor))
}


/// Ошибка разбора данных координат.
fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(super::DecompileFormat::Woff2.name(), message)
}
