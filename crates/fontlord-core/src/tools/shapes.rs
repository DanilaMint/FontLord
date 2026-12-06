//! Примитивы: линия, круг, прямоугольник, треугольник.
//!
//! Каждый примитив превращается в путь из одного замкнутого контура,
//! поэтому дальше с ними работают общие операции: отрисовка, выбор,
//! редактирование точек и экспорт шрифта.

use crate::geometry::{Contour, Path, Point, Segment};
use crate::tools::brush::{disc, stroke_outline};

/// Линия заданной толщины.
pub fn line(from: Point, to: Point, width: f32) -> Path {
    stroke_outline(&[from, to], width)
}

/// Круг (диск) заданного радиуса.
pub fn circle(center: Point, radius: f32) -> Path {
    disc(center, radius)
}

/// Прямоугольник по двум противоположным углам.
pub fn rectangle(corner_a: Point, corner_b: Point) -> Path {
    let min_x = corner_a.x.min(corner_b.x);
    let max_x = corner_a.x.max(corner_b.x);
    let min_y = corner_a.y.min(corner_b.y);
    let max_y = corner_a.y.max(corner_b.y);

    let mut contour = Contour::new(Point::new(min_x, min_y));
    contour
        .segments
        .push(Segment::Line(Point::new(max_x, min_y)));
    contour
        .segments
        .push(Segment::Line(Point::new(max_x, max_y)));
    contour
        .segments
        .push(Segment::Line(Point::new(min_x, max_y)));
    contour
        .segments
        .push(Segment::Line(Point::new(min_x, min_y)));
    contour.closed = true;

    Path {
        contours: vec![contour],
    }
}

/// Треугольник по трём вершинам.
pub fn triangle(first: Point, second: Point, third: Point) -> Path {
    let mut contour = Contour::new(first);
    contour.segments.push(Segment::Line(second));
    contour.segments.push(Segment::Line(third));
    contour.segments.push(Segment::Line(first));
    contour.closed = true;

    Path {
        contours: vec![contour],
    }
}

/// Овал (эллипс) по двум крайним точкам.
pub fn ellipse(bound_a: Point, bound_b: Point) -> Path {
    let center = Point::new((bound_a.x + bound_b.x) * 0.5, (bound_a.y + bound_b.y) * 0.5);
    let radius_x = (bound_b.x - bound_a.x).abs() * 0.5;
    let radius_y = (bound_b.y - bound_a.y).abs() * 0.5;
    if radius_x <= 0.0 || radius_y <= 0.0 {
        return Path::new();
    }

    // Аппроксимация эллипса четырьмя кубическими кривыми.
    let kx = radius_x * 0.552_284_8;
    let ky = radius_y * 0.552_284_8;
    let mut contour = Contour::new(center + Point::new(radius_x, 0.0));
    contour.segments.push(Segment::Cubic(
        center + Point::new(radius_x, ky),
        center + Point::new(kx, radius_y),
        center + Point::new(0.0, radius_y),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-kx, radius_y),
        center + Point::new(-radius_x, ky),
        center + Point::new(-radius_x, 0.0),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-radius_x, -ky),
        center + Point::new(-kx, -radius_y),
        center + Point::new(0.0, -radius_y),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(kx, -radius_y),
        center + Point::new(radius_x, -ky),
        center + Point::new(radius_x, 0.0),
    ));
    contour.closed = true;

    Path {
        contours: vec![contour],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_has_expected_bounds() {
        let path = rectangle(Point::new(10.0, 20.0), Point::new(110.0, 70.0));
        let bounds = path.bounds().expect("границы вычисляются");
        assert_eq!(bounds.min, Point::new(10.0, 20.0));
        assert_eq!(bounds.max, Point::new(110.0, 70.0));
    }

    #[test]
    fn rectangle_area_matches_sides() {
        let path = rectangle(Point::new(0.0, 0.0), Point::new(100.0, 50.0));
        assert!((path.signed_area(128).abs() - 5000.0).abs() < 1.0);
    }

    #[test]
    fn triangle_area_matches_formula() {
        let path = triangle(
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(0.0, 100.0),
        );
        assert!((path.signed_area(128).abs() - 5000.0).abs() < 1.0);
    }

    #[test]
    fn circle_area_is_pi_r_squared() {
        let path = circle(Point::new(0.0, 0.0), 50.0);
        let expected = std::f32::consts::PI * 2500.0;
        assert!((path.signed_area(128).abs() - expected).abs() / expected < 0.001);
    }

    #[test]
    fn line_has_expected_length() {
        let path = line(Point::new(0.0, 0.0), Point::new(100.0, 0.0), 10.0);
        let bounds = path.bounds().expect("границы вычисляются");
        assert!((bounds.width() - 110.0).abs() < 0.5);
        assert!((bounds.height() - 10.0).abs() < 0.5);
    }
}
