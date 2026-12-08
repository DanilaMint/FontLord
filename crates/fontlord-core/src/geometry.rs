//! Геометрические примитивы: точки, сегменты кривых, контуры и пути.
//!
//! Все координаты — в единицах шрифта (font units). Экранные преобразования
//! (зум, панорама) применяются только при отрисовке.

use rayon::prelude::*;

use serde::{Deserialize, Serialize};

/// Порог числа контуров, начиная с которого расчёт распараллеливается.
///
/// Ниже порога накладные расходы rayon превышают выигрыш, поэтому мелкие
/// пути считаются последовательно.
const PARALLEL_MIN_CONTOURS: usize = 64;

/// Порог числа контуров для параллельного расчёта границ.
///
/// Расчёт границ заметно дешевле площади, поэтому порог выше: при меньшем
/// числе контуров накладные расходы rayon не окупаются.
const BOUNDS_PARALLEL_MIN_CONTOURS: usize = 256;

/// Число шагов аппроксимации кривых при вычислении границ пути.
const BOUNDS_FLATTEN_STEPS: u32 = 8;

/// Точка на плоскости.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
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

    /// Поворот точки вокруг `center` на угол `angle_rad` (в радианах).
    ///
    /// Положительный угол — поворот против часовой стрелки.
    pub fn rotate_about(self, center: Point, angle_rad: f32) -> Point {
        let (sin, cos) = angle_rad.sin_cos();
        let dx = self.x - center.x;
        let dy = self.y - center.y;
        Point::new(
            center.x + dx * cos - dy * sin,
            center.y + dx * sin + dy * cos,
        )
    }

    /// Расстояние от точки до отрезка.
    pub fn distance_to_segment(self, a: Point, b: Point) -> f32 {
        let ab = b - a;
        let len_sq = ab.x * ab.x + ab.y * ab.y;
        if len_sq <= f32::EPSILON {
            return self.distance_to(a);
        }
        let t = (((self.x - a.x) * ab.x + (self.y - a.y) * ab.y) / len_sq).clamp(0.0, 1.0);
        self.distance_to(a + ab.scale(t))
    }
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

impl std::ops::Mul<f32> for Point {
    type Output = Point;

    fn mul(self, factor: f32) -> Point {
        Point::new(self.x * factor, self.y * factor)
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
                    mt * mt * mt * from.x
                        + 3.0 * mt * mt * t * c1.x
                        + 3.0 * mt * t * t * c2.x
                        + t * t * t * to.x,
                    mt * mt * mt * from.y
                        + 3.0 * mt * mt * t * c1.y
                        + 3.0 * mt * t * t * c2.y
                        + t * t * t * to.y,
                )
            }
        }
    }

    /// Разбиение сегмента на ломаную из `steps` частей (без дублирования концов).
    pub fn flatten(&self, from: Point, steps: u32) -> Vec<Point> {
        let steps = steps.max(1);
        let mut points = Vec::with_capacity(steps as usize);
        for step in 1..=steps {
            points.push(self.point_at(from, step as f32 / steps as f32));
        }
        points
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

    /// Разбиение контура на ломаную (абсолютные координаты).
    pub fn flatten(&self, steps: u32) -> Vec<Point> {
        let mut points = vec![self.start];
        let mut current = self.start;
        for segment in &self.segments {
            points.extend(segment.flatten(current, steps));
            current = segment.end_point();
        }
        points
    }

    /// Опорные точки контура: начало и концы сегментов.
    ///
    /// Именно эти точки показываются и перетаскиваются в режиме редактирования
    /// кривых (инструмент «Bezier»).
    pub fn node_positions(&self) -> Vec<Point> {
        let mut nodes = vec![self.start];
        nodes.extend(self.segments.iter().map(Segment::end_point));
        nodes
    }

    /// Перемещение опорной точки контура.
    ///
    /// Номер узла соответствует индексу в [`Contour::node_positions`]: `0` —
    /// начало контура, `i > 0` — конец сегмента `i - 1`. Контрольные точки
    /// кривых не перемещаются: так форма меняется предсказуемо.
    ///
    /// Возвращает `false`, если узла с таким номером нет.
    pub fn move_node(&mut self, index: usize, delta: Point) -> bool {
        if index == 0 {
            self.start = self.start + delta;
            // Замкнутый контур: начало совпадает с концом последнего сегмента.
            if self.closed {
                if let Some(Segment::Line(to)) = self.segments.last_mut() {
                    *to = *to + delta;
                } else if let Some(Segment::Quad(_, to)) = self.segments.last_mut() {
                    *to = *to + delta;
                } else if let Some(Segment::Cubic(_, _, to)) = self.segments.last_mut() {
                    *to = *to + delta;
                }
            }
            return true;
        }

        let segment_index = index - 1;
        let Some(segment) = self.segments.get_mut(segment_index) else {
            return false;
        };
        match segment {
            Segment::Line(to) => *to = *to + delta,
            Segment::Quad(_, to) => *to = *to + delta,
            Segment::Cubic(_, _, to) => *to = *to + delta,
        }
        true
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
        self.contours
            .iter()
            .all(|contour| contour.segments.is_empty())
    }

    /// Общее число сегментов во всех контурах.
    pub fn segment_count(&self) -> usize {
        self.contours.iter().map(|c| c.segments.len()).sum()
    }

    /// Разбиение всех контуров на ломаные.
    ///
    /// Для больших путей контуры обрабатываются параллельно; порядок
    /// контуров в результате сохраняется.
    pub fn flatten(&self, steps: u32) -> Vec<Vec<Point>> {
        if self.contours.len() < PARALLEL_MIN_CONTOURS {
            return self.flatten_sequential(steps);
        }
        self.contours
            .par_iter()
            .map(|contour| contour.flatten(steps))
            .collect()
    }

    /// Последовательный вариант [`Path::flatten`] — эталон для тестов и бенчмарков.
    pub fn flatten_sequential(&self, steps: u32) -> Vec<Vec<Point>> {
        self.contours
            .iter()
            .map(|contour| contour.flatten(steps))
            .collect()
    }

    /// Границы пути; `None`, если в контурах нет ни одной точки.
    ///
    /// Контуры считаются параллельно, но результат бит-в-бит совпадает
    /// с последовательным вариантом: границы контуров объединяются в том же
    /// порядке, что и контуры в пути.
    pub fn bounds(&self) -> Option<Bounds> {
        if self.contours.len() < BOUNDS_PARALLEL_MIN_CONTOURS {
            return self.bounds_sequential();
        }
        let per_contour: Vec<Option<Bounds>> = self
            .contours
            .par_iter()
            .map(|contour| contour_bounds(contour, BOUNDS_FLATTEN_STEPS))
            .collect();
        merge_bounds(per_contour)
    }

    /// Последовательный вариант [`Path::bounds`] — эталон для тестов и бенчмарков.
    pub fn bounds_sequential(&self) -> Option<Bounds> {
        let per_contour: Vec<Option<Bounds>> = self
            .contours
            .iter()
            .map(|contour| contour_bounds(contour, BOUNDS_FLATTEN_STEPS))
            .collect();
        merge_bounds(per_contour)
    }

    /// Площадь фигуры по правилу знаков (аппроксимация по ломаным).
    ///
    /// `steps` — число отрезков на каждый криволинейный сегмент: чем больше
    /// значение, тем точнее результат. Используется в тестах и при отладке:
    /// площадь круга должна быть близка к πr².
    pub fn signed_area(&self, steps: u32) -> f32 {
        if self.contours.len() < PARALLEL_MIN_CONTOURS {
            return self.signed_area_sequential(steps);
        }
        // Площади контуров считаются параллельно, но складываются в порядке
        // контуров: результат бит-в-бит совпадает с последовательным вариантом.
        let per_contour: Vec<f32> = self
            .contours
            .par_iter()
            .map(|contour| contour_area(contour, steps))
            .collect();
        per_contour.iter().sum()
    }

    /// Последовательный вариант [`Path::signed_area`] — эталон для тестов и бенчмарков.
    pub fn signed_area_sequential(&self, steps: u32) -> f32 {
        let mut area = 0.0;
        for contour in &self.contours {
            area += contour_area(contour, steps);
        }
        area
    }

    /// Сдвигает все точки пути на указанный вектор.
    pub fn translate(&mut self, delta: Point) {
        for contour in &mut self.contours {
            contour.start = contour.start + delta;
            for segment in &mut contour.segments {
                *segment = match *segment {
                    Segment::Line(to) => Segment::Line(to + delta),
                    Segment::Quad(control, to) => Segment::Quad(control + delta, to + delta),
                    Segment::Cubic(c1, c2, to) => {
                        Segment::Cubic(c1 + delta, c2 + delta, to + delta)
                    }
                };
            }
        }
    }

    /// Масштабирует все точки пути относительно точки `center`.
    ///
    /// `factor` должен быть больше нуля; при `factor == 1.0` путь не меняется.
    pub fn scale_about(&mut self, center: Point, factor: f32) {
        for contour in &mut self.contours {
            contour.start = scale_point_about(contour.start, center, factor);
            for segment in &mut contour.segments {
                *segment = match *segment {
                    Segment::Line(to) => {
                        Segment::Line(scale_point_about(to, center, factor))
                    }
                    Segment::Quad(control, to) => Segment::Quad(
                        scale_point_about(control, center, factor),
                        scale_point_about(to, center, factor),
                    ),
                    Segment::Cubic(c1, c2, to) => Segment::Cubic(
                        scale_point_about(c1, center, factor),
                        scale_point_about(c2, center, factor),
                        scale_point_about(to, center, factor),
                    ),
                };
            }
        }
    }

    /// Поворачивает все точки пути вокруг точки `center` на угол `angle_rad`.
    ///
    /// Положительный угол — поворот против часовой стрелки.
    pub fn rotate_about(&mut self, center: Point, angle_rad: f32) {
        for contour in &mut self.contours {
            contour.start = contour.start.rotate_about(center, angle_rad);
            for segment in &mut contour.segments {
                *segment = match *segment {
                    Segment::Line(to) => Segment::Line(to.rotate_about(center, angle_rad)),
                    Segment::Quad(control, to) => Segment::Quad(
                        control.rotate_about(center, angle_rad),
                        to.rotate_about(center, angle_rad),
                    ),
                    Segment::Cubic(c1, c2, to) => Segment::Cubic(
                        c1.rotate_about(center, angle_rad),
                        c2.rotate_about(center, angle_rad),
                        to.rotate_about(center, angle_rad),
                    ),
                };
            }
        }
    }

    /// Расстояние от точки до ближайшей кривой пути.
    /// `None`, если путь пуст.
    pub fn distance_to_point(&self, point: Point, steps: u32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for contour in &self.contours {
            let points = contour.flatten(steps);
            if points.is_empty() {
                continue;
            }
            for index in 0..points.len().saturating_sub(1) {
                let distance = point.distance_to_segment(points[index], points[index + 1]);
                best = Some(match best {
                    Some(current) => current.min(distance),
                    None => distance,
                });
            }
            if contour.closed && points.len() > 2 {
                let distance = point.distance_to_segment(points[points.len() - 1], points[0]);
                best = Some(match best {
                    Some(current) => current.min(distance),
                    None => distance,
                });
            }
        }
        best
    }
}

/// Масштабирование точки относительно центра масштабирования.
fn scale_point_about(point: Point, center: Point, factor: f32) -> Point {
    Point::new(
        center.x + (point.x - center.x) * factor,
        center.y + (point.y - center.y) * factor,
    )
}

/// Границы одного контура; `None`, если контур пуст.
fn contour_bounds(contour: &Contour, steps: u32) -> Option<Bounds> {
    let mut result: Option<Bounds> = None;
    let mut current = contour.start;
    for segment in &contour.segments {
        for point in segment.flatten(current, steps) {
            result = Some(match result {
                Some(bounds) => bounds.expand_to(point),
                None => Bounds::from_point(point),
            });
        }
        current = segment.end_point();
    }
    result = Some(match result {
        Some(bounds) => bounds.expand_to(contour.start),
        None => Bounds::from_point(contour.start),
    });
    result
}

/// Площадь одного контура по правилу знаков.
fn contour_area(contour: &Contour, steps: u32) -> f32 {
    let points = contour.flatten(steps);
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        sum += current.x * next.y - next.x * current.y;
    }
    sum * 0.5
}

/// Объединение границ контуров в порядке контуров.
fn merge_bounds(per_contour: Vec<Option<Bounds>>) -> Option<Bounds> {
    let mut result: Option<Bounds> = None;
    for bounds in per_contour.into_iter().flatten() {
        result = Some(match result {
            Some(current) => current.expand_to(bounds.min).expand_to(bounds.max),
            None => bounds,
        });
    }
    result
}

/// Прямоугольник в единицах шрифта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn from_point(point: Point) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    /// Расширяет границы до включения точки.
    pub fn expand_to(&self, point: Point) -> Bounds {
        Bounds {
            min: Point::new(self.min.x.min(point.x), self.min.y.min(point.y)),
            max: Point::new(self.max.x.max(point.x), self.max.y.max(point.y)),
        }
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Point {
        Point::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
        )
    }

    /// Пересекаются ли прямоугольники по площади.
    ///
    /// Касание границ пересечением не считается: прямоугольники должны
    /// иметь общую область положительной площади.
    pub fn intersects(&self, other: &Bounds) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }

    /// Пересекаются ли прямоугольники хотя бы по одной точке (включая касание).
    pub fn overlaps_touching(&self, other: &Bounds) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
    }

    /// Содержит ли прямоугольник точку (с допуском).
    pub fn contains(&self, point: Point, tolerance: f32) -> bool {
        point.x >= self.min.x - tolerance
            && point.x <= self.max.x + tolerance
            && point.y >= self.min.y - tolerance
            && point.y <= self.max.y + tolerance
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
        let n = Point::new(3.0, 4.0)
            .normalized()
            .expect("вектор не нулевой");
        assert!((n.length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn empty_path_is_empty() {
        assert!(Path::new().is_empty());
        assert_eq!(Path::new().segment_count(), 0);
    }

    #[test]
    fn distance_to_segment_is_measured_to_the_line() {
        let a = Point::new(0.0, 0.0);
        let b = Point::new(10.0, 0.0);
        assert!((Point::new(5.0, 3.0).distance_to_segment(a, b) - 3.0).abs() < 1e-6);
        assert!((Point::new(-4.0, 0.0).distance_to_segment(a, b) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn nodes_can_be_moved_for_bezier_editing() {
        let mut contour = Contour::new(Point::new(0.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(100.0, 0.0)));
        contour
            .segments
            .push(Segment::Line(Point::new(100.0, 100.0)));
        contour.closed = true;

        let nodes = contour.node_positions();
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[1], Point::new(100.0, 0.0));

        assert!(contour.move_node(1, Point::new(10.0, -20.0)));
        assert_eq!(contour.node_positions()[1], Point::new(110.0, -20.0));
        assert_eq!(contour.end_point(), Point::new(100.0, 100.0));

        assert!(!contour.move_node(99, Point::new(1.0, 1.0)));
    }

    #[test]
    fn moving_start_node_of_closed_contour_moves_last_segment_end() {
        let mut contour = Contour::new(Point::new(0.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(50.0, 50.0)));
        contour.closed = true;

        assert!(contour.move_node(0, Point::new(5.0, 5.0)));
        assert_eq!(contour.start, Point::new(5.0, 5.0));
        assert_eq!(contour.end_point(), Point::new(55.0, 55.0));
    }

    #[test]
    fn bounds_cover_all_contours() {
        let mut path = Path::new();
        let mut contour = Contour::new(Point::new(0.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(10.0, 20.0)));
        path.contours.push(contour);

        let bounds = path.bounds().expect("границы вычисляются");
        assert_eq!(bounds.min, Point::new(0.0, 0.0));
        assert_eq!(bounds.max, Point::new(10.0, 20.0));
    }

    /// Путь из множества контуров — заведомо больше порога параллелизации.
    fn many_contour_path(count: usize) -> Path {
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

    #[test]
    fn parallel_bounds_match_sequential_bit_for_bit() {
        let path = many_contour_path(300);
        let parallel = path.bounds().expect("границы вычисляются");
        let sequential = path.bounds_sequential().expect("границы вычисляются");
        assert_eq!(parallel.min.x.to_bits(), sequential.min.x.to_bits());
        assert_eq!(parallel.min.y.to_bits(), sequential.min.y.to_bits());
        assert_eq!(parallel.max.x.to_bits(), sequential.max.x.to_bits());
        assert_eq!(parallel.max.y.to_bits(), sequential.max.y.to_bits());
    }

    #[test]
    fn parallel_signed_area_matches_sequential_bit_for_bit() {
        let path = many_contour_path(300);
        assert_eq!(
            path.signed_area(16).to_bits(),
            path.signed_area_sequential(16).to_bits()
        );
    }

    #[test]
    fn parallel_flatten_matches_sequential_bit_for_bit() {
        let path = many_contour_path(300);
        assert_eq!(path.flatten(8), path.flatten_sequential(8));
    }

    #[test]
    fn point_rotates_about_center_counter_clockwise() {
        let center = Point::new(10.0, 10.0);
        // Поворот на 90° против часовой стрелки: (1, 0) -> (0, 1).
        let rotated = Point::new(11.0, 10.0).rotate_about(center, std::f32::consts::FRAC_PI_2);
        assert!((rotated.x - 10.0).abs() < 1e-5);
        assert!((rotated.y - 11.0).abs() < 1e-5);
    }

    #[test]
    fn rotating_by_zero_angle_keeps_point() {
        let point = Point::new(3.0, 7.0);
        let rotated = point.rotate_about(Point::new(1.0, 1.0), 0.0);
        assert!((rotated.x - point.x).abs() < 1e-6);
        assert!((rotated.y - point.y).abs() < 1e-6);
    }

    #[test]
    fn full_turn_returns_point_to_same_place() {
        let point = Point::new(-4.0, 9.0);
        let rotated = point.rotate_about(Point::new(2.0, 2.0), 2.0 * std::f32::consts::PI);
        assert!((rotated.x - point.x).abs() < 1e-4);
        assert!((rotated.y - point.y).abs() < 1e-4);
    }

    /// Путь с сегментами всех типов.
    fn mixed_path() -> Path {
        let mut path = Path::new();
        let mut contour = Contour::new(Point::new(0.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(10.0, 0.0)));
        contour.segments.push(Segment::Quad(
            Point::new(15.0, 5.0),
            Point::new(10.0, 10.0),
        ));
        contour
            .segments
            .push(Segment::Cubic(Point::new(5.0, 12.0), Point::new(0.0, 12.0), Point::new(0.0, 0.0)));
        path.contours.push(contour);
        path
    }

    #[test]
    fn scale_about_multiplies_distances_from_center() {
        let mut path = Path::new();
        let mut contour = Contour::new(Point::new(0.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(10.0, 0.0)));
        contour.segments.push(Segment::Line(Point::new(10.0, 10.0)));
        path.contours.push(contour);
        path.scale_about(Point::new(0.0, 0.0), 2.0);
        let bounds = path.bounds().expect("границы вычисляются");
        assert!((bounds.max.x - 20.0).abs() < 1e-4);
        assert!((bounds.max.y - 20.0).abs() < 1e-4);
    }

    #[test]
    fn scale_about_with_unit_factor_keeps_path() {
        let original = mixed_path();
        let mut path = original.clone();
        path.scale_about(Point::new(5.0, 5.0), 1.0);
        assert_eq!(path, original);
    }

    #[test]
    fn scale_about_keeps_center_point_fixed() {
        let mut path = Path::new();
        let mut contour = Contour::new(Point::new(50.0, 50.0));
        contour.segments.push(Segment::Line(Point::new(60.0, 50.0)));
        path.contours.push(contour);
        path.scale_about(Point::new(50.0, 50.0), 3.0);
        assert_eq!(path.contours[0].start, Point::new(50.0, 50.0));
        assert_eq!(
            path.contours[0].segments[0],
            Segment::Line(Point::new(80.0, 50.0))
        );
    }

    #[test]
    fn rotate_about_turns_path_by_angle() {
        let mut path = Path::new();
        let mut contour = Contour::new(Point::new(1.0, 0.0));
        contour.segments.push(Segment::Line(Point::new(2.0, 0.0)));
        path.contours.push(contour);
        path.rotate_about(Point::new(0.0, 0.0), std::f32::consts::FRAC_PI_2);
        assert!((path.contours[0].start.x - 0.0).abs() < 1e-5);
        assert!((path.contours[0].start.y - 1.0).abs() < 1e-5);
        let Segment::Line(to) = path.contours[0].segments[0] else {
            panic!("ожидался отрезок");
        };
        assert!((to.x - 0.0).abs() < 1e-5);
        assert!((to.y - 2.0).abs() < 1e-5);
    }

    #[test]
    fn rotate_about_transforms_control_points_of_curves() {
        let mut path = mixed_path();
        path.rotate_about(Point::new(0.0, 0.0), std::f32::consts::FRAC_PI_2);
        let Segment::Quad(control, _) = path.contours[0].segments[1] else {
            panic!("ожидалась квадратичная кривая");
        };
        // Точка (15, 5) после поворота на 90° становится (-5, 15).
        assert!((control.x + 5.0).abs() < 1e-4);
        assert!((control.y - 15.0).abs() < 1e-4);
    }

    #[test]
    fn bounds_intersect_when_overlapping_by_area() {
        let a = Bounds {
            min: Point::new(0.0, 0.0),
            max: Point::new(10.0, 10.0),
        };
        let b = Bounds {
            min: Point::new(5.0, 5.0),
            max: Point::new(15.0, 15.0),
        };
        assert!(a.intersects(&b));
        assert!(b.intersects(&a));
    }

    #[test]
    fn touching_bounds_do_not_intersect() {
        let a = Bounds {
            min: Point::new(0.0, 0.0),
            max: Point::new(10.0, 10.0),
        };
        let b = Bounds {
            min: Point::new(10.0, 0.0),
            max: Point::new(20.0, 10.0),
        };
        assert!(!a.intersects(&b));
        assert!(!b.intersects(&a));
    }

    #[test]
    fn disjoint_bounds_do_not_intersect() {
        let a = Bounds {
            min: Point::new(0.0, 0.0),
            max: Point::new(10.0, 10.0),
        };
        let b = Bounds {
            min: Point::new(20.0, 20.0),
            max: Point::new(30.0, 30.0),
        };
        assert!(!a.intersects(&b));
    }

    #[test]
    fn small_paths_keep_sequential_results() {
        let path = many_contour_path(4);
        assert_eq!(path.bounds(), path.bounds_sequential());
        assert_eq!(
            path.signed_area(8).to_bits(),
            path.signed_area_sequential(8).to_bits()
        );
        assert_eq!(path.flatten(4), path.flatten_sequential(4));
    }
}
