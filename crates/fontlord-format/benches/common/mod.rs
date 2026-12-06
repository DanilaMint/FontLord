//! Общие детерминированные данные для бенчмарков крейта форматов.
//!
//! Модуль подключается к каждому бенчмарку через `mod common;`, поэтому
//! неиспользуемые в конкретном бенчмарке помощники отключены линтером.

#![allow(dead_code)]

use fontlord_core::document::{Element, ElementId, ElementKind, Glyph, Project};
use fontlord_core::geometry::{Contour, Path, Point, Segment};

/// Детерминированный проект с заданным числом глифов.
///
/// Глифы идут подряд по кодам символов, начиная с `U+0100`, поэтому проект
/// всегда одинаков и не содержит повторяющихся символов.
pub fn project(glyph_count: usize) -> Project {
    let mut project = Project {
        name: "Benchmark".to_string(),
        units_per_em: 1000,
        ascender: 800,
        descender: -200,
        ..Project::default()
    };
    for index in 0..glyph_count {
        let codepoint = char::from_u32(0x0100 + index as u32).unwrap_or('?');
        let mut glyph = Glyph::new(codepoint);
        glyph.advance_width = 600;
        let element = Element::new(
            ElementId(index as u64 + 1),
            ElementKind::Shape,
            glyph_path(index),
        );
        glyph.elements.push(element);
        project.glyphs.push(glyph);
    }
    project
}

/// Путь глифа: прямоугольник и кривая с кубическим сегментом.
pub fn glyph_path(index: usize) -> Path {
    let x = (index % 20) as f32 * 30.0;
    let y = (index / 20) as f32 * 30.0;

    let mut path = Path::new();
    let mut rectangle = Contour::new(Point::new(x, y));
    rectangle
        .segments
        .push(Segment::Line(Point::new(x + 20.0, y)));
    rectangle
        .segments
        .push(Segment::Line(Point::new(x + 20.0, y + 20.0)));
    rectangle
        .segments
        .push(Segment::Line(Point::new(x, y + 20.0)));
    rectangle.closed = true;
    path.contours.push(rectangle);

    let mut curve = Contour::new(Point::new(x, y + 30.0));
    curve.segments.push(Segment::Cubic(
        Point::new(x + 5.0, y + 40.0),
        Point::new(x + 15.0, y + 20.0),
        Point::new(x + 20.0, y + 30.0),
    ));
    curve.closed = true;
    path.contours.push(curve);
    path
}
