//! Чистая логика холста: преобразование координат, построение фигур, поиск узлов.
//!
//! Функции модуля не зависят от GPUI — их удобно тестировать без дисплея.

use fontlord_core::document::{Element, ElementId, Glyph};
use fontlord_core::editing::selection::selection_bounds;
use fontlord_core::geometry::{Bounds, Path, Point, Segment};
use fontlord_core::tools::brush::stroke_outline;
use fontlord_core::tools::hittest::hit_test_element;
use fontlord_core::tools::optimize::optimize_stroke_points;
use fontlord_core::tools::shapes;
use fontlord_core::tools::{OptimizationMode, Tool, smooth_points};

/// Масштаб холста по умолчанию (пикселей на единицу шрифта).
pub const DEFAULT_ZOOM: f32 = 0.4;
/// Минимальный масштаб холста.
pub const MIN_ZOOM: f32 = 0.05;
/// Максимальный масштаб холста.
pub const MAX_ZOOM: f32 = 8.0;
/// Допуск попадания по элементу и по узлу кривой (единицы шрифта).
pub const HIT_TOLERANCE: f32 = 6.0;
/// Коэффициент приближения инструмента «Масштаб».
pub const ZOOM_STEP: f32 = 1.25;
/// Радиус маркера рамки трансформации (пиксели).
pub const HANDLE_RADIUS: f32 = 7.0;
/// Ширина кольца вокруг рамки, где доступен поворот (пиксели).
pub const ROTATE_RING: f32 = 12.0;
/// Шаг поворота при нажатом Shift (градусы).
pub const ROTATE_STEP_DEG: f32 = 7.5;
/// Минимальный коэффициент масштабирования по одной оси.
pub const MIN_SCALE_FACTOR: f32 = 0.01;
/// Максимальный коэффициент масштабирования по одной оси.
pub const MAX_SCALE_FACTOR: f32 = 100.0;

/// Преобразование между экраном (пиксели, Y вниз) и единицами шрифта (Y вверх).
///
/// `pan` — точка единиц шрифта, попадающая в левый нижний угол холста.
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// Отпечаток содержимого пути.
///
/// Нужен, чтобы тесселированный путь перестраивался только тогда, когда
/// контур действительно изменился, а не при каждом кадре.
pub fn path_content_hash(path: &Path) -> u64 {
    /// Смещение и множитель хеша FNV-1a.
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn feed(hash: &mut u64, value: f32) {
        *hash ^= u64::from(value.to_bits());
        *hash = hash.wrapping_mul(PRIME);
    }

    let mut hash = OFFSET;
    for contour in &path.contours {
        feed(&mut hash, contour.start.x);
        feed(&mut hash, contour.start.y);
        for segment in &contour.segments {
            match segment {
                Segment::Line(to) => {
                    feed(&mut hash, to.x);
                    feed(&mut hash, to.y);
                }
                Segment::Quad(control, to) => {
                    feed(&mut hash, control.x);
                    feed(&mut hash, control.y);
                    feed(&mut hash, to.x);
                    feed(&mut hash, to.y);
                }
                Segment::Cubic(control_a, control_b, to) => {
                    feed(&mut hash, control_a.x);
                    feed(&mut hash, control_a.y);
                    feed(&mut hash, control_b.x);
                    feed(&mut hash, control_b.y);
                    feed(&mut hash, to.x);
                    feed(&mut hash, to.y);
                }
            }
        }
        feed(&mut hash, if contour.closed { 1.0 } else { 0.0 });
    }
    hash
}

/// Замкнутый контур росчерка кисти по точкам ввода.
///
/// `mode` задаёт режим оптимизации: он убирает лишние точки ломаной и
/// сглаживает дрожание мыши, из-за которого кривые получаются «плотными».
pub fn stroke_to_path(
    points: &[Point],
    width: f32,
    smoothing: u32,
    mode: OptimizationMode,
    pixel_size: f32,
) -> Path {
    if points.is_empty() {
        return Path::new();
    }
    let smoothed = smooth_points(points, smoothing);
    let optimized = optimize_stroke_points(&smoothed, mode, width, pixel_size);
    let path = stroke_outline(&optimized, width);
    crate::log_debug!(
        "росчерок: режим={mode:?} ширина={width} сглаживание={smoothing} \
         точки: вход={} после сглаживания={} после оптимизации={} \
         сегментов контура={}",
        points.len(),
        smoothed.len(),
        optimized.len(),
        path.segment_count()
    );
    path
}

/// Размер пикселя экрана в единицах шрифта.
///
/// Нужен оптимизатору: допуск упрощения задаётся в пикселях, потому что
/// шум мыши приходит с разрешением экрана.
pub fn pixel_size(zoom: f32) -> f32 {
    1.0 / zoom.max(MIN_ZOOM)
}

/// Шаг точек ввода: медианное расстояние между соседними точками.
///
/// Показывает, с какой плотностью приходит мышь: от этого зависит, какой
/// допуск упрощения имеет смысл.
pub fn input_step(points: &[Point]) -> f32 {
    if points.len() < 2 {
        return 0.0;
    }
    let mut distances: Vec<f32> = points
        .windows(2)
        .map(|pair| pair[0].distance_to(pair[1]))
        .collect();
    distances.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    distances[distances.len() / 2]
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

/// Маркер рамки трансформации: четыре угла и середины сторон.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformHandle {
    /// Левый верхний угол.
    TopLeft,
    /// Середина верхней стороны.
    Top,
    /// Правый верхний угол.
    TopRight,
    /// Середина правой стороны.
    Right,
    /// Правый нижний угол.
    BottomRight,
    /// Середина нижней стороны.
    Bottom,
    /// Левый нижний угол.
    BottomLeft,
    /// Середина левой стороны.
    Left,
}

impl TransformHandle {
    /// Все маркеры рамки в порядке обхода.
    pub const ALL: [TransformHandle; 8] = [
        TransformHandle::TopLeft,
        TransformHandle::Top,
        TransformHandle::TopRight,
        TransformHandle::Right,
        TransformHandle::BottomRight,
        TransformHandle::Bottom,
        TransformHandle::BottomLeft,
        TransformHandle::Left,
    ];

    /// Затрагивает ли маркер горизонтальное масштабирование.
    pub fn affects_x(self) -> bool {
        matches!(
            self,
            TransformHandle::TopLeft
                | TransformHandle::TopRight
                | TransformHandle::Right
                | TransformHandle::BottomRight
                | TransformHandle::BottomLeft
                | TransformHandle::Left
        )
    }

    /// Затрагивает ли маркер вертикальное масштабирование.
    pub fn affects_y(self) -> bool {
        matches!(
            self,
            TransformHandle::TopLeft
                | TransformHandle::Top
                | TransformHandle::TopRight
                | TransformHandle::BottomRight
                | TransformHandle::Bottom
                | TransformHandle::BottomLeft
        )
    }
}

/// Положение маркеров рамки трансформации в единицах шрифта.
///
/// Углы и середины сторон располагаются по границам прямоугольника `bounds`.
pub fn handle_positions(bounds: Bounds) -> [(TransformHandle, Point); 8] {
    let min = bounds.min;
    let max = bounds.max;
    let mid_x = (min.x + max.x) * 0.5;
    let mid_y = (min.y + max.y) * 0.5;
    [
        (TransformHandle::TopLeft, Point::new(min.x, max.y)),
        (TransformHandle::Top, Point::new(mid_x, max.y)),
        (TransformHandle::TopRight, Point::new(max.x, max.y)),
        (TransformHandle::Right, Point::new(max.x, mid_y)),
        (TransformHandle::BottomRight, Point::new(max.x, min.y)),
        (TransformHandle::Bottom, Point::new(mid_x, min.y)),
        (TransformHandle::BottomLeft, Point::new(min.x, min.y)),
        (TransformHandle::Left, Point::new(min.x, mid_y)),
    ]
}

/// Неподвижная точка отсчёта при перетаскивании маркера.
///
/// Для углов это противоположный угол, для середин сторон — середина
/// противоположной стороны.
pub fn handle_anchor(bounds: Bounds, handle: TransformHandle) -> Point {
    let min = bounds.min;
    let max = bounds.max;
    let mid_x = (min.x + max.x) * 0.5;
    let mid_y = (min.y + max.y) * 0.5;
    match handle {
        TransformHandle::TopLeft => Point::new(max.x, min.y),
        TransformHandle::Top => Point::new(mid_x, min.y),
        TransformHandle::TopRight => Point::new(min.x, min.y),
        TransformHandle::Right => Point::new(min.x, mid_y),
        TransformHandle::BottomRight => Point::new(min.x, max.y),
        TransformHandle::Bottom => Point::new(mid_x, max.y),
        TransformHandle::BottomLeft => Point::new(max.x, max.y),
        TransformHandle::Left => Point::new(max.x, mid_y),
    }
}

/// Коэффициенты масштабирования по осям при перетаскивании маркера.
///
/// `origin` — исходное положение маркера, `current` — текущая позиция
/// указателя, `anchor` — неподвижная точка отсчёта. Оси, не затрагиваемые
/// маркером, остаются с коэффициентом 1.
pub fn scale_ratios(
    handle: TransformHandle,
    anchor: Point,
    origin: Point,
    current: Point,
) -> Point {
    let ratio = |start: f32, fixed: f32, now: f32| {
        let span = start - fixed;
        if span.abs() < f32::EPSILON {
            1.0
        } else {
            ((now - fixed) / span).clamp(MIN_SCALE_FACTOR, MAX_SCALE_FACTOR)
        }
    };
    let x = if handle.affects_x() {
        ratio(origin.x, anchor.x, current.x)
    } else {
        1.0
    };
    let y = if handle.affects_y() {
        ratio(origin.y, anchor.y, current.y)
    } else {
        1.0
    };
    Point::new(x, y)
}

/// Пропорциональный коэффициент по большей из осей.
pub fn proportional_ratio(ratios: Point) -> f32 {
    if ratios.x.abs() >= ratios.y.abs() {
        ratios.x
    } else {
        ratios.y
    }
}

/// Угол направления от центра к точке (в радианах).
pub fn cursor_angle(center: Point, point: Point) -> f32 {
    (point.y - center.y).atan2(point.x - center.x)
}

/// Округление угла поворота до кратного шагу (в радианах).
pub fn snap_angle(angle: f32, step_deg: f32) -> f32 {
    let step = step_deg.to_radians();
    if step <= f32::EPSILON {
        return angle;
    }
    (angle / step).round() * step
}

/// Масштабирование пути по осям относительно точки отсчёта.
///
/// Ядро умеет только равномерное масштабирование, поэтому независимое
/// изменение ширины и высоты выполняется здесь: точки пути растягиваются по
/// осям относительно точки отсчёта.
pub fn scale_path_about_axes(path: &mut Path, anchor: Point, factor_x: f32, factor_y: f32) {
    let map = |point: Point| {
        Point::new(
            anchor.x + (point.x - anchor.x) * factor_x,
            anchor.y + (point.y - anchor.y) * factor_y,
        )
    };
    for contour in &mut path.contours {
        contour.start = map(contour.start);
        for segment in &mut contour.segments {
            *segment = match *segment {
                Segment::Line(to) => Segment::Line(map(to)),
                Segment::Quad(control, to) => Segment::Quad(map(control), map(to)),
                Segment::Cubic(control_a, control_b, to) => {
                    Segment::Cubic(map(control_a), map(control_b), map(to))
                }
            };
        }
    }
}

/// Рамка трансформации выделения в экранных координатах.
#[derive(Clone, Debug)]
pub struct TransformFrame {
    /// Границы выделения в единицах шрифта.
    pub bounds: Bounds,
    /// Прямоугольник рамки на экране.
    pub rect: Bounds,
    /// Маркеры рамки в экранных координатах.
    pub handles: Vec<(TransformHandle, Point)>,
}

/// Рамка трансформации по текущему выделению.
///
/// `None`, если выделение пусто или у выделенных элементов нет границ.
pub fn transform_frame(
    glyph: &Glyph,
    ids: &[ElementId],
    transform: &ViewTransform,
) -> Option<TransformFrame> {
    let bounds = selection_bounds(glyph, ids)?;
    let rect = screen_bounds(bounds, transform);
    let handles = handle_positions(bounds)
        .into_iter()
        .map(|(handle, point)| (handle, transform.to_screen(point)))
        .collect();
    Some(TransformFrame {
        bounds,
        rect,
        handles,
    })
}

/// Прямоугольник в экранных координатах по границам в единицах шрифта.
pub fn screen_bounds(bounds: Bounds, transform: &ViewTransform) -> Bounds {
    let first = transform.to_screen(bounds.min);
    let second = transform.to_screen(bounds.max);
    Bounds {
        min: Point::new(first.x.min(second.x), first.y.min(second.y)),
        max: Point::new(first.x.max(second.x), first.y.max(second.y)),
    }
}

/// Маркер рамки под указателем.
pub fn hit_transform_handles(
    handles: &[(TransformHandle, Point)],
    cursor: Point,
    radius: f32,
) -> Option<TransformHandle> {
    handles
        .iter()
        .filter(|(_, point)| point.distance_to(cursor) <= radius)
        .min_by(|(_, first), (_, second)| {
            first
                .distance_to(cursor)
                .partial_cmp(&second.distance_to(cursor))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(handle, _)| *handle)
}

/// Находится ли указатель в кольце вокруг рамки (снаружи её).
///
/// Используется для включения режима поворота.
pub fn near_frame_edge(rect: Bounds, cursor: Point, ring: f32) -> bool {
    let dx = (rect.min.x - cursor.x).max(0.0).max(cursor.x - rect.max.x);
    let dy = (rect.min.y - cursor.y).max(0.0).max(cursor.y - rect.max.y);
    let distance = dx.hypot(dy);
    distance > f32::EPSILON && distance <= ring
}

/// Прямоугольник выделения по двум точкам в единицах шрифта.
pub fn rect_from_points(from: Point, to: Point) -> Bounds {
    Bounds {
        min: Point::new(from.x.min(to.x), from.y.min(to.y)),
        max: Point::new(from.x.max(to.x), from.y.max(to.y)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Прямоугольник выделения для тестов рамки трансформации.
    fn test_bounds() -> Bounds {
        Bounds {
            min: Point::new(0.0, 0.0),
            max: Point::new(100.0, 50.0),
        }
    }

    #[test]
    fn handle_positions_cover_corners_and_midpoints() {
        let positions = handle_positions(test_bounds());
        assert_eq!(positions.len(), 8);
        let corner = positions
            .iter()
            .find(|(handle, _)| *handle == TransformHandle::TopRight)
            .map(|(_, point)| *point)
            .expect("маркер есть");
        assert_eq!(corner, Point::new(100.0, 50.0));
        let middle = positions
            .iter()
            .find(|(handle, _)| *handle == TransformHandle::Top)
            .map(|(_, point)| *point)
            .expect("маркер есть");
        assert_eq!(middle, Point::new(50.0, 50.0));
    }

    #[test]
    fn handle_anchor_is_opposite_corner() {
        let anchor = handle_anchor(test_bounds(), TransformHandle::TopLeft);
        assert_eq!(anchor, Point::new(100.0, 0.0));
        let anchor = handle_anchor(test_bounds(), TransformHandle::Right);
        assert_eq!(anchor, Point::new(0.0, 25.0));
    }

    #[test]
    fn scale_ratios_follow_pointer_on_both_axes() {
        let bounds = test_bounds();
        let handle = TransformHandle::TopRight;
        let anchor = handle_anchor(bounds, handle);
        let origin = Point::new(100.0, 50.0);
        let ratios = scale_ratios(handle, anchor, origin, Point::new(200.0, 25.0));
        assert!((ratios.x - 2.0).abs() < 1e-4);
        assert!((ratios.y - 0.5).abs() < 1e-4);
    }

    #[test]
    fn scale_ratios_keep_unaffected_axis_unchanged() {
        let bounds = test_bounds();
        let handle = TransformHandle::Right;
        let anchor = handle_anchor(bounds, handle);
        let origin = Point::new(100.0, 25.0);
        let ratios = scale_ratios(handle, anchor, origin, Point::new(50.0, 90.0));
        assert!((ratios.x - 0.5).abs() < 1e-4);
        assert_eq!(ratios.y, 1.0);
    }

    #[test]
    fn proportional_ratio_takes_larger_axis() {
        let ratios = Point::new(2.0, 0.5);
        assert!((proportional_ratio(ratios) - 2.0).abs() < 1e-4);
        let ratios = Point::new(0.5, 3.0);
        assert!((proportional_ratio(ratios) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn angle_is_measured_from_center() {
        let center = Point::new(0.0, 0.0);
        assert!(cursor_angle(center, Point::new(1.0, 0.0)).abs() < 1e-5);
        assert!(
            (cursor_angle(center, Point::new(0.0, 1.0)) - std::f32::consts::FRAC_PI_2).abs() < 1e-5
        );
    }

    #[test]
    fn snap_angle_rounds_to_step() {
        let snapped = snap_angle(10.0, ROTATE_STEP_DEG);
        let steps = snapped.to_degrees() / ROTATE_STEP_DEG;
        assert!((steps - steps.round()).abs() < 1e-4);
    }

    #[test]
    fn hit_transform_handles_finds_nearest_handle() {
        let handles = handle_positions(test_bounds()).to_vec();
        assert_eq!(
            hit_transform_handles(&handles, Point::new(100.0, 50.0), 5.0),
            Some(TransformHandle::TopRight)
        );
        assert_eq!(
            hit_transform_handles(&handles, Point::new(500.0, 500.0), 5.0),
            None
        );
    }

    #[test]
    fn near_frame_edge_detects_ring_outside_frame() {
        let rect = Bounds {
            min: Point::new(0.0, 0.0),
            max: Point::new(100.0, 100.0),
        };
        assert!(near_frame_edge(rect, Point::new(105.0, 50.0), 12.0));
        assert!(!near_frame_edge(rect, Point::new(130.0, 50.0), 12.0));
        assert!(!near_frame_edge(rect, Point::new(50.0, 50.0), 12.0));
    }

    #[test]
    fn rect_from_points_normalizes_corners() {
        let rect = rect_from_points(Point::new(100.0, 50.0), Point::new(0.0, 0.0));
        assert_eq!(rect.min, Point::new(0.0, 0.0));
        assert_eq!(rect.max, Point::new(100.0, 50.0));
    }

    #[test]
    fn axes_scale_changes_only_requested_dimension() {
        let mut path = shapes::rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        scale_path_about_axes(&mut path, Point::new(0.0, 0.0), 2.0, 1.0);
        let bounds = path.bounds().expect("границы есть");
        assert!((bounds.width() - 200.0).abs() < 1.0);
        assert!((bounds.height() - 100.0).abs() < 1.0);
    }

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
        let path = stroke_to_path(&points, 20.0, 1, OptimizationMode::None, 2.5);
        assert_eq!(path.contours.len(), 1);
        assert!(path.contours[0].closed);
    }

    /// Мышь даёт точки примерно через 2.4 пикселя с шумом в доли пикселя.
    fn mouse_scribble() -> Vec<Point> {
        let pixel = 2.5;
        (0..60usize)
            .map(|index| {
                let t = index as f32;
                let noise = if index.is_multiple_of(2) { 0.6 } else { -0.6 };
                Point::new(t * pixel * 2.4, (t * 0.3).sin() * 6.0 + noise)
            })
            .collect()
    }

    #[test]
    fn optimizer_removes_pixel_level_jitter() {
        // Шум мыши приходит с разрешением экрана: оптимизатор должен убирать
        // большую часть таких точек, иначе контур выходит «гранёным».
        let points = mouse_scribble();
        let raw = stroke_to_path(&points, 40.0, 0, OptimizationMode::None, 2.5);
        let optimized = stroke_to_path(&points, 40.0, 0, OptimizationMode::Balanced, 2.5);
        assert!(
            optimized.segment_count() * 2 < raw.segment_count(),
            "оптимизатор должен убирать большую часть точек: {} против {}",
            optimized.segment_count(),
            raw.segment_count()
        );
    }

    #[test]
    fn aggressive_optimizer_removes_more_than_balanced() {
        let points = mouse_scribble();
        let balanced = stroke_to_path(&points, 40.0, 0, OptimizationMode::Balanced, 2.5);
        let aggressive = stroke_to_path(&points, 40.0, 0, OptimizationMode::Aggressive, 2.5);
        assert!(
            aggressive.segment_count() <= balanced.segment_count(),
            "агрессивный режим должен оставлять не больше точек: {} против {}",
            aggressive.segment_count(),
            balanced.segment_count()
        );
    }

    #[test]
    fn optimization_removes_extra_stroke_vertices() {
        // Росчерок с дрожанием: без оптимизации контур повторяет каждую точку,
        // агрессивный режим оставляет только существенные вершины.
        let points: Vec<Point> = (0..40)
            .map(|index| {
                let t = index as f32;
                Point::new(t * 10.0, (t * 0.5).sin() * 4.0)
            })
            .collect();
        let raw = stroke_to_path(&points, 40.0, 0, OptimizationMode::None, 2.5);
        let optimized = stroke_to_path(&points, 40.0, 0, OptimizationMode::Aggressive, 2.5);
        assert!(
            optimized.segment_count() < raw.segment_count(),
            "оптимизация должна уменьшить число вершин: {} против {}",
            optimized.segment_count(),
            raw.segment_count()
        );
    }

    #[test]
    fn empty_stroke_gives_empty_path() {
        assert!(stroke_to_path(&[], 20.0, 1, OptimizationMode::None, 2.5).is_empty());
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
                Tool::Cursor,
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
