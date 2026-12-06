//! Сбор пути глифа из событий контура, которые присылает `read-fonts`.
//!
//! Внутренняя геометрия FontLord использует только кубические кривые,
//! поэтому квадратичные кривые шрифта переводятся в кубические точно:
//! `c1 = p0 + 2/3 (q - p0)`, `c2 = p2 + 2/3 (q - p2)`.

use fontlord_core::geometry::{Contour, Path, Point, Segment};
use read_fonts::model::glyph::outline::PathSink;

/// Допуск сравнения точек при поиске замыкающего отрезка.
const CLOSE_EPSILON: f32 = 0.01;

/// Управляющие точки кубической кривой, эквивалентной квадратичной.
///
/// `from` — начало квадратичной кривой, `control` — её контрольная точка,
/// `to` — конец. Результат — пара контрольных точек кубической кривой.
pub(crate) fn cubic_controls(from: Point, control: Point, to: Point) -> (Point, Point) {
    let first = from + (control - from).scale(2.0 / 3.0);
    let second = to + (control - to).scale(2.0 / 3.0);
    (first, second)
}

/// Собирает путь из событий контура.
///
/// События приходят в порядке: начало контура, сегменты, закрытие контура.
#[derive(Debug, Default)]
pub struct OutlineBuilder {
    contours: Vec<Contour>,
    current: Option<Contour>,
}

impl OutlineBuilder {
    /// Возвращает собранный путь.
    pub(crate) fn finish(self) -> Path {
        Path {
            contours: self.contours,
        }
    }

    /// Текущая точка контура: конец последнего сегмента или начало.
    fn current_point(&self) -> Point {
        match &self.current {
            Some(contour) => contour.end_point(),
            None => Point::new(0.0, 0.0),
        }
    }

    /// Добавляет сегмент в текущий контур.
    fn push(&mut self, segment: Segment) {
        if let Some(contour) = self.current.as_mut() {
            contour.segments.push(segment);
        }
    }

    /// Закрывает контур: если последняя точка не совпадает с началом,
    /// добавляется прямой отрезок обратно к началу.
    fn close_current(&mut self) {
        let Some(contour) = self.current.as_mut() else {
            return;
        };
        let end = contour.end_point();
        let start = contour.start;
        if (end.x - start.x).abs() > CLOSE_EPSILON || (end.y - start.y).abs() > CLOSE_EPSILON {
            contour.segments.push(Segment::Line(start));
        }
        contour.closed = true;
    }
}

impl PathSink for OutlineBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        if let Some(contour) = self.current.take() {
            self.contours.push(contour);
        }
        self.current = Some(Contour::new(Point::new(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push(Segment::Line(Point::new(x, y)));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let from = self.current_point();
        let control = Point::new(cx0, cy0);
        let to = Point::new(x, y);
        let (first, second) = cubic_controls(from, control, to);
        self.push(Segment::Cubic(first, second, to));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.push(Segment::Cubic(
            Point::new(cx0, cy0),
            Point::new(cx1, cy1),
            Point::new(x, y),
        ));
    }

    fn close(&mut self) {
        self.close_current();
        if let Some(contour) = self.current.take() {
            self.contours.push(contour);
        }
    }
}
