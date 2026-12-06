//! Геометрические примитивы: точки, сегменты кривых, контуры и пути.
//!
//! Все координаты — в единицах шрифта (font units). Экранные преобразования
//! (зум, панорама) применяются только при отрисовке.

use serde::{Deserialize, Serialize};

/// Точка на плоскости.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl std::ops::Add for Point {
    type Output = Point;

    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl std::ops::Sub for Point {
    type Output = Point;

    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn scale(self, factor: f32) -> Point {
        Point::new(self.x * factor, self.y * factor)
    }

    /// Линейная интерполяция между двумя точками.
    pub fn lerp(self, other: Point, t: f32) -> Point {
        Point::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn distance_to(self, other: Point) -> f32 {
        (self - other).length()
    }

    /// Нормализованный вектор; для нулевого вектора возвращается `None`.
    pub fn normalized(self) -> Option<Point> {
        let len = self.length();
        if len > f32::EPSILON {
            Some(self.scale(1.0 / len))
        } else {
            None
        }
    }

    /// Перпендикулярный вектор (поворот на 90° против часовой стрелки).
    pub fn perpendicular(self) -> Point {
        Point::new(-self.y, self.x)
    }

    /// Значение не является конечным числом.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Сегмент пути.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Segment {
    /// Прямая отрезка.
    Line(Point),
    /// Квадратичная кривая: контрольная точка и конец.
    Quad(Point, Point),
    /// Кубическая кривая: две контрольные точки и конец.
    Cubic(Point, Point, Point),
}

impl Segment {
    /// Конечная точка сегмента.
    pub fn end_point(&self) -> Point {
        match *self {
            Segment::Line(to) => to,
            Segment::Quad(_, to) => to,
            Segment::Cubic(_, _, to) => to,
        }
    }

    /// Точка на сегменте для параметра `t` из диапазона [0; 1].
    /// `from` — начальная точка сегмента.
    pub fn point_at(&self, from: Point, t: f32) -> Point {
        let t = t.clamp(0.0, 1.0);
        match *self {
            Segment::Line(to) => from.lerp(to, t),
            Segment::Quad(control, to) => {
                let mt = 1.0 - t;
                Point::new(
                    mt * mt * from.x + 2.0 * mt * t * control.x + t * t * to.x,
                    mt * mt * from.y + 2.0 * mt * t * control.y + t * t * to.y,
                )
            }
            Segment::Cubic(c1, c2, to) => {
                let mt = 1.0 - t;
                Point::new(
                    mt * mt * mt * from.x + 3.0 * mt * mt * t * c1.x + 3.0 * mt * t * t * c2.x + t * t * t * to.x,
                    mt * mt * mt * from.y + 3.0 * mt * mt * t * c1.y + 3.0 * mt * t * t * c2.y + t * t * t * to.y,
                )
            }
        }
    }

    /// Приблизительная длина сегмента (аппроксимация по контрольным точкам).
    pub fn approximate_length(&self) -> f32 {
        match *self {
            Segment::Line(to) => to.length(),
            Segment::Quad(control, to) => (control.length() + to.length()) * 0.75,
            Segment::Cubic(c1, c2, to) => (c1.length() + c2.length() + to.length()) * 0.5,
        }
    }
}

/// Замкнутый или незамкнутый контур пути.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Contour {
    pub start: Point,
    pub segments: Vec<Segment>,
    pub closed: bool,
}

impl Contour {
    pub fn new(start: Point) -> Self {
        Self {
            start,
            segments: Vec::new(),
            closed: false,
        }
    }

    /// Конечная точка контура.
    pub fn end_point(&self) -> Point {
        self.segments
            .last()
            .map(Segment::end_point)
            .unwrap_or(self.start)
    }

    /// Приблизительная длина контура.
    pub fn approximate_length(&self) -> f32 {
        self.segments
            .iter()
            .map(Segment::approximate_length)
            .sum()
    }
}

/// Путь — набор контуров.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub contours: Vec<Contour>,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    /// Путь без контуров считается пустым и не попадает в документ.
    pub fn is_empty(&self) -> bool {
        self.contours.iter().all(|contour| contour.segments.is_empty())
    }

    /// Общее число сегментов во всех контурах.
    pub fn segment_count(&self) -> usize {
        self.contours.iter().map(|c| c.segments.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_arithmetic_works() {
        let a = Point::new(3.0, 4.0);
        assert_eq!(a.length(), 5.0);
        assert_eq!(a + Point::new(1.0, 1.0), Point::new(4.0, 5.0));
        assert_eq!(a - Point::new(1.0, 1.0), Point::new(2.0, 3.0));
    }

    #[test]
    fn normalized_of_zero_vector_is_none() {
        assert!(Point::new(0.0, 0.0).normalized().is_none());
        let n = Point::new(3.0, 4.0).normalized().expect("вектор не нулевой");
        assert!((n.length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn empty_path_is_empty() {
        assert!(Path::new().is_empty());
        assert_eq!(Path::new().segment_count(), 0);
    }
}
