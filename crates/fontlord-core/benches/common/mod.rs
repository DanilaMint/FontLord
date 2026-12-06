//! Общие детерминированные данные для бенчмарков ядра.
//!
//! Модуль подключается к каждому бенчмарку через `mod common;`, поэтому
//! неиспользуемые в конкретном бенчмарке помощники отключены линтером.

#![allow(dead_code)]

use fontlord_core::document::{Element, ElementId, ElementKind, Glyph};
use fontlord_core::geometry::{Contour, Path, Point, Segment};
use fontlord_core::tools::shapes::rectangle;

/// Детерминированный росчерок из заданного числа точек.
pub fn stroke_points(count: usize) -> Vec<Point> {
    (0..count)
        .map(|index| {
            let t = index as f32;
            Point::new(t * 1.5, (t * 0.25).sin() * 20.0)
        })
        .collect()
}

/// Путь из заданного числа контуров (прямые и кривые).
pub fn contour_path(count: usize) -> Path {
    let mut path = Path::new();
    for index in 0..count {
        let x = index as f32 * 3.0;
        let mut contour = Contour::new(Point::new(x, 0.0));
        contour
            .segments
            .push(Segment::Line(Point::new(x + 10.0, 5.0)));
        contour.segments.push(Segment::Quad(
            Point::new(x + 20.0, 15.0),
            Point::new(x + 10.0, 30.0),
        ));
        contour.segments.push(Segment::Cubic(
            Point::new(x, 40.0),
            Point::new(x - 5.0, 20.0),
            Point::new(x, 0.0),
        ));
        contour.closed = true;
        path.contours.push(contour);
    }
    path
}

/// Набор элементов глифа, разложенных сеткой.
pub fn elements(count: usize) -> Vec<Element> {
    (0..count)
        .map(|index| {
            let x = (index % 10) as f32 * 20.0;
            let y = (index / 10) as f32 * 20.0;
            Element::new(
                ElementId(index as u64 + 1),
                ElementKind::Shape,
                rectangle(Point::new(x, y), Point::new(x + 10.0, y + 10.0)),
            )
        })
        .collect()
}

/// Глиф с заданным числом элементов.
pub fn glyph(count: usize) -> Glyph {
    let mut glyph = Glyph::new('A');
    glyph.elements = elements(count);
    glyph
}
