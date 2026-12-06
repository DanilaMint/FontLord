//! Чистая логика холста: преобразование координат, построение фигур, поиск узлов.
//!
//! Функции модуля не зависят от GPUI — их удобно тестировать без дисплея.

use fontlord_core::document::{Element, ElementId};
use fontlord_core::geometry::{Path, Point};
use fontlord_core::tools::brush::stroke_outline;
use fontlord_core::tools::hittest::hit_test_element;
use fontlord_core::tools::shapes;
use fontlord_core::tools::{Tool, smooth_points};

/// Масштаб холста по умолчанию (пикселей на единицу шрифта).
pub const DEFAULT_ZOOM: f32 = 0.4;
/// Минимальный масштаб холста.
pub const MIN_ZOOM: f32 = 0.05;
/// Максимальный масштаб холста.
pub const MAX_ZOOM: f32 = 8.0;
/// Шаг базовой сетки в единицах шрифта.
pub const GRID_STEP: f32 = 100.0;
/// Допуск попадания по элементу и по узлу кривой (единицы шрифта).
pub const HIT_TOLERANCE: f32 = 6.0;

/// Преобразование между экраном (пиксели, Y вниз) и единицами шрифта (Y вверх).
///
/// `pan` — точка единиц шрифта, попадающая в левый нижний угол холста.
#[derive(Clone, Copy, Debug)]
pub struct ViewTransform {
    /// Масштаб: пикселей на единицу шрифта.
    pub zoom: f32,
    /// Смещение вида холста в единицах шрифта.
    pub pan: Point,
    /// Левый верхний угол холста в пикселях окна.
    pub origin: Point,
    /// Ширина холста в пикселях.
    pub width: f32,
    /// Высота холста в пикселях.
    pub height: f32,
}

impl ViewTransform {
    /// Создаёт преобразование; некорректный масштаб заменяется значением по умолчанию.
    pub fn new(zoom: f32, pan: Point, origin: Point, width: f32, height: f32) -> Self {
        let zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            DEFAULT_ZOOM
        };
        Self {
            zoom,
            pan,
            origin,
            width,
            height,
        }
    }

    /// Точка единиц шрифта в экранных координатах окна.
    pub fn to_screen(&self, point: Point) -> Point {
        Point::new(
            self.origin.x + (point.x - self.pan.x) * self.zoom,
            self.origin.y + self.height - (point.y - self.pan.y) * self.zoom,
        )
    }

    /// Экранная точка в единицах шрифта.
    pub fn to_font(&self, screen: Point) -> Point {
        Point::new(
            self.pan.x + (screen.x - self.origin.x) / self.zoom,
            self.pan.y + (self.origin.y + self.height - screen.y) / self.zoom,
        )
    }

    /// Новый масштаб, при котором точка под курсором остаётся на месте.
    pub fn zoomed_at(&self, cursor: Point, factor: f32) -> Self {
        let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (zoom - self.zoom).abs() < f32::EPSILON {
            return *self;
        }
        let anchor = self.to_font(cursor);
        let pan = Point::new(
            anchor.x - (cursor.x - self.origin.x) / zoom,
            anchor.y - (self.origin.y + self.height - cursor.y) / zoom,
        );
        Self { zoom, pan, ..*self }
    }
}

/// Замкнутый контур росчерка кисти по точкам ввода.
pub fn stroke_to_path(points: &[Point], width: f32, smoothing: u32) -> Path {
    if points.is_empty() {
        return Path::new();
    }
    let smoothed = smooth_points(points, smoothing);
    stroke_outline(&smoothed, width)
}

/// Путь примитива по инструменту; `None` для инструментов без примитива.
pub fn shape_for(tool: Tool, from: Point, to: Point, width: f32) -> Option<Path> {
    match tool {
        Tool::Line => Some(shapes::line(from, to, width)),
        Tool::Circle => {
            let center = Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
            Some(shapes::circle(center, from.distance_to(to) * 0.5))
        }
        Tool::Rectangle => Some(shapes::rectangle(from, to)),
        Tool::Triangle => {
            let left = from.x.min(to.x);
            let right = from.x.max(to.x);
            let bottom = from.y.min(to.y);
            let top = to.y.max(from.y);
            Some(shapes::triangle(
                Point::new(left, bottom),
                Point::new(right, bottom),
                Point::new((left + right) * 0.5, top),
            ))
        }
        _ => None,
    }
}

/// Элемент под точкой: выбирается верхний из пересекающихся.
pub fn hit_element_at(elements: &[Element], point: Point, tolerance: f32) -> Option<ElementId> {
    elements
        .iter()
        .rev()
        .find(|element| hit_test_element(element, point, tolerance))
        .map(|element| element.id)
}

/// Ближайший узел контура к точке: номер контура и номер узла.
pub fn nearest_node(path: &Path, point: Point, tolerance: f32) -> Option<(usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for (contour_index, contour) in path.contours.iter().enumerate() {
        for (node_index, node) in contour.node_positions().iter().enumerate() {
            let distance = node.distance_to(point);
            if distance > tolerance {
                continue;
            }
            match best {
                Some((current, _, _)) if current <= distance => {}
                _ => best = Some((distance, contour_index, node_index)),
            }
        }
    }
    best.map(|(_, contour_index, node_index)| (contour_index, node_index))
}

/// Перемещение узла контура в пути.
pub fn move_node(path: &mut Path, contour: usize, node: usize, delta: Point) -> bool {
    match path.contours.get_mut(contour) {
        Some(contour) => contour.move_node(node, delta),
        None => false,
    }
}

/// Опорные точки первого контура пути — их показывает инструмент «Bezier».
pub fn contour_nodes(path: &Path) -> Vec<Point> {
    match path.contours.first() {
        Some(contour) => contour.node_positions(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_and_font_coordinates_are_inverse() {
        let transform = ViewTransform::new(
            0.5,
            Point::new(0.0, 0.0),
            Point::new(10.0, 20.0),
            400.0,
            300.0,
        );
        let font = Point::new(100.0, 200.0);
        let screen = transform.to_screen(font);
        let back = transform.to_font(screen);
        assert!((back.x - font.x).abs() < 1e-3);
        assert!((back.y - font.y).abs() < 1e-3);
    }

    #[test]
    fn zoom_keeps_point_under_cursor() {
        let transform = ViewTransform::new(
            DEFAULT_ZOOM,
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            800.0,
            600.0,
        );
        let cursor = Point::new(400.0, 300.0);
        let anchor = transform.to_font(cursor);
        let zoomed = transform.zoomed_at(cursor, 1.25);
        let moved = zoomed.to_font(cursor);
        assert!((moved.x - anchor.x).abs() < 1e-3);
        assert!((moved.y - anchor.y).abs() < 1e-3);
        assert!((zoomed.zoom - DEFAULT_ZOOM * 1.25).abs() < 1e-5);
    }

    #[test]
    fn zoom_is_clamped() {
        let transform = ViewTransform::new(
            DEFAULT_ZOOM,
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            800.0,
            600.0,
        );
        assert_eq!(
            transform.zoomed_at(Point::new(0.0, 0.0), 1000.0).zoom,
            MAX_ZOOM
        );
        assert_eq!(
            transform.zoomed_at(Point::new(0.0, 0.0), 0.0001).zoom,
            MIN_ZOOM
        );
    }

    #[test]
    fn stroke_creates_single_closed_contour() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(50.0, 20.0),
            Point::new(100.0, 0.0),
        ];
        let path = stroke_to_path(&points, 20.0, 1);
        assert_eq!(path.contours.len(), 1);
        assert!(path.contours[0].closed);
    }

    #[test]
    fn empty_stroke_gives_empty_path() {
        assert!(stroke_to_path(&[], 20.0, 1).is_empty());
    }

    #[test]
    fn circle_primitive_is_built_from_drag() {
        let path = shape_for(
            Tool::Circle,
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            20.0,
        );
        let path = path.expect("круг строится");
        let bounds = path.bounds().expect("границы есть");
        assert!((bounds.width() - 100.0).abs() < 0.5);
        assert!((bounds.height() - 100.0).abs() < 0.5);
    }

    #[test]
    fn tools_without_primitive_give_no_path() {
        assert!(
            shape_for(
                Tool::Brush,
                Point::new(0.0, 0.0),
                Point::new(1.0, 1.0),
                20.0
            )
            .is_none()
        );
        assert!(
            shape_for(
                Tool::Selection,
                Point::new(0.0, 0.0),
                Point::new(1.0, 1.0),
                20.0
            )
            .is_none()
        );
    }

    #[test]
    fn nearest_node_finds_closest_point() {
        let path = shapes::rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        let found = nearest_node(&path, Point::new(2.0, 0.0), HIT_TOLERANCE);
        assert_eq!(found, Some((0, 0)));
        assert!(nearest_node(&path, Point::new(500.0, 500.0), HIT_TOLERANCE).is_none());
    }

    #[test]
    fn moving_node_changes_path() {
        let mut path = shapes::rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        assert!(move_node(&mut path, 0, 1, Point::new(10.0, 0.0)));
        assert!(!move_node(&mut path, 5, 1, Point::new(10.0, 0.0)));
    }
}
