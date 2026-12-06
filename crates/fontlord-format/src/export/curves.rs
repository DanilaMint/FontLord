//! Перевод геометрии проекта в квадратичные контуры TrueType.
//!
//! Внутренние кривые проекта — кубические (`Segment::Cubic`), а таблица
//! `glyf` допускает только прямые и квадратичные сегменты. Поэтому каждый
//! кубический сегмент разбивается на два квадратичных.
//!
//! Разбиение выполняется методом де Кастельо в точке `t = 0.5`:
//! куб делится на две половины, каждая половина аппроксимируется квадратной
//! кривой, причём контрольная точка подбирается так, чтобы квадратичная
//! кривая проходила через середину своей половины куба точно (см.
//! [`cubic_to_quadratics`]). Ошибка аппроксимации при этом минимальна среди
//! квадратичных кривых с теми же концами.

use fontlord_core::geometry::{Contour, Path, Point, Segment};
use rayon::prelude::*;

/// Точка квадратичного контура.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadPoint {
    /// Координаты точки в единицах шрифта.
    pub point: Point,
    /// `true` — точка лежит на кривой, `false` — управляющая точка.
    pub on_curve: bool,
}

/// Контур в квадратичном представлении.
pub type QuadContour = Vec<QuadPoint>;

/// Границы контура в единицах шрифта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadBounds {
    pub x_min: f32,
    pub y_min: f32,
    pub x_max: f32,
    pub y_max: f32,
}

/// Допуск совпадения двух точек при склейке контура.
const SAME_POINT_EPSILON: f32 = 0.01;

/// Число шагов при разбиении кривой на ломаную (для вычисления границ).
const FLATTEN_STEPS: u32 = 16;

/// Порог числа контуров, после которого перевод распараллеливается.
const PARALLEL_MIN_CONTOURS: usize = 16;

/// Сравнивает точки с допуском.
fn points_equal(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < SAME_POINT_EPSILON && (a.y - b.y).abs() < SAME_POINT_EPSILON
}

/// Середина отрезка между двумя точками.
fn midpoint(a: Point, b: Point) -> Point {
    (a + b) * 0.5
}

/// Разбивает кубическую кривую на две квадратичные.
///
/// Возвращает пары `(контрольная точка, конец)` для первой и второй половины.
/// Середина исходного куба является концом первой квадратичной кривой и
/// одновременно её точкой при `t = 0.5`, поэтому ошибка в середине равна нулю.
pub fn cubic_to_quadratics(p0: Point, c1: Point, c2: Point, p3: Point) -> [(Point, Point); 2] {
    // Де Кастельо: деление куба на две половины в точке t = 0.5.
    let a = (p0 + c1) * 0.5;
    let b = (c1 + c2) * 0.5;
    let c = (c2 + p3) * 0.5;
    let d = (a + b) * 0.5;
    let e = (b + c) * 0.5;
    let mid = (d + e) * 0.5;

    // Контрольная точка квадратичной аппроксимации половины куба:
    // Q = (3*C1 - P0 + 3*C2 - P3) / 4 — проходит через середину куба.
    let q1 = (a * 3.0 - p0 + d * 3.0 - mid) * 0.25;
    let q2 = (e * 3.0 - mid + c * 3.0 - p3) * 0.25;

    [(q1, mid), (q2, p3)]
}

/// Точка квадратичной кривой для параметра `t` из диапазона [0; 1].
pub fn quadratic_point(from: Point, control: Point, to: Point, t: f32) -> Point {
    let t = t.clamp(0.0, 1.0);
    let mt = 1.0 - t;
    Point::new(
        mt * mt * from.x + 2.0 * mt * t * control.x + t * t * to.x,
        mt * mt * from.y + 2.0 * mt * t * control.y + t * t * to.y,
    )
}

/// Переводит контур проекта в квадратичный контур TrueType.
pub fn convert_contour(contour: &Contour) -> QuadContour {
    let mut points: QuadContour = vec![QuadPoint {
        point: contour.start,
        on_curve: true,
    }];
    let mut current = contour.start;

    for segment in &contour.segments {
        match *segment {
            Segment::Line(to) => points.push(QuadPoint {
                point: to,
                on_curve: true,
            }),
            Segment::Quad(control, to) => {
                points.push(QuadPoint {
                    point: control,
                    on_curve: false,
                });
                points.push(QuadPoint {
                    point: to,
                    on_curve: true,
                });
            }
            Segment::Cubic(c1, c2, to) => {
                let [(q1, mid), (q2, end)] = cubic_to_quadratics(current, c1, c2, to);
                points.push(QuadPoint {
                    point: q1,
                    on_curve: false,
                });
                points.push(QuadPoint {
                    point: mid,
                    on_curve: true,
                });
                points.push(QuadPoint {
                    point: q2,
                    on_curve: false,
                });
                points.push(QuadPoint {
                    point: end,
                    on_curve: true,
                });
            }
        }
        current = segment.end_point();
    }

    // В замкнутом контуре последняя точка совпадает с начальной: в `glyf`
    // замыкание подразумевается, лишнюю точку убираем.
    if contour.closed && points.len() > 1 {
        let last = points[points.len() - 1].point;
        if points_equal(last, contour.start) {
            points.pop();
        }
    }

    points
}

/// Переводит все контуры пути в квадратичные контуры TrueType.
pub fn convert_path(path: &Path) -> Vec<QuadContour> {
    path.contours
        .iter()
        .map(convert_contour)
        .filter(|contour| contour.len() >= 2)
        .collect()
}

/// Переводит контуры пути в квадратичные и одновременно считает их границы.
///
/// Границы объединяются последовательно, поэтому результат не зависит от
/// порядка обработки контуров. При `parallel` контуры переводятся и
/// измеряются параллельно, но порядок результата сохраняется.
pub fn convert_path_with_bounds(
    path: &Path,
    parallel: bool,
) -> (Vec<QuadContour>, Option<QuadBounds>) {
    let converted: Vec<(QuadContour, Option<QuadBounds>)> =
        if parallel && path.contours.len() >= PARALLEL_MIN_CONTOURS {
            path.contours
                .par_iter()
                .map(|contour| {
                    let points = convert_contour(contour);
                    let bounds = contour_bounds(&points);
                    (points, bounds)
                })
                .collect()
        } else {
            path.contours
                .iter()
                .map(|contour| {
                    let points = convert_contour(contour);
                    let bounds = contour_bounds(&points);
                    (points, bounds)
                })
                .collect()
        };

    let mut contours = Vec::with_capacity(converted.len());
    let mut bounds: Option<QuadBounds> = None;
    for (points, contour_bounds_value) in converted {
        if points.len() < 2 {
            continue;
        }
        contours.push(points);
        bounds = union_bounds(bounds, contour_bounds_value);
    }
    (contours, bounds)
}

/// Один сегмент квадратичного контура.
struct QuadSegment {
    from: Point,
    control: Option<Point>,
    to: Point,
}

/// Разбивает квадратичный контур на сегменты прямых и квадратичных кривых.
fn contour_segments(contour: &QuadContour) -> Vec<QuadSegment> {
    let count = contour.len();
    if count == 0 {
        return Vec::new();
    }

    // Начальная точка контура должна лежать на кривой.
    let (start, start_index) = match contour.iter().position(|p| p.on_curve) {
        Some(index) => (contour[index].point, index),
        None => (midpoint(contour[count - 1].point, contour[0].point), 0),
    };

    let mut segments: Vec<QuadSegment> = Vec::new();
    let mut current = start;
    let mut index = (start_index + 1) % count;
    let mut consumed = 0usize;

    while consumed < count {
        let point = contour[index];
        if point.on_curve {
            segments.push(QuadSegment {
                from: current,
                control: None,
                to: point.point,
            });
            current = point.point;
            index = (index + 1) % count;
            consumed += 1;
        } else {
            // Две управляющие точки подряд: между ними подразумевается
            // промежуточная точка на кривой — середина отрезка.
            let next = contour[(index + 1) % count];
            let end = if next.on_curve {
                next.point
            } else {
                midpoint(point.point, next.point)
            };
            segments.push(QuadSegment {
                from: current,
                control: Some(point.point),
                to: end,
            });
            current = end;
            index = (index + 2) % count;
            consumed += 2;
        }
    }

    // Замыкаем контур: последняя точка соединяется с начальной.
    if !points_equal(current, start) {
        segments.push(QuadSegment {
            from: current,
            control: None,
            to: start,
        });
    }

    segments
}

/// Разбивает квадратичный контур на ломаную (для вычисления границ).
pub fn flatten_contour(contour: &QuadContour) -> Vec<Point> {
    let mut points = Vec::new();
    for segment in contour_segments(contour) {
        for step in 1..=FLATTEN_STEPS {
            let t = step as f32 / FLATTEN_STEPS as f32;
            let point = match segment.control {
                Some(control) => quadratic_point(segment.from, control, segment.to, t),
                None => segment.from.lerp(segment.to, t),
            };
            points.push(point);
        }
    }
    points
}

/// Границы квадратичного контура; `None` — контур пуст.
pub fn contour_bounds(contour: &QuadContour) -> Option<QuadBounds> {
    let mut result: Option<QuadBounds> = None;
    for point in flatten_contour(contour) {
        result = Some(match result {
            Some(current) => QuadBounds {
                x_min: current.x_min.min(point.x),
                y_min: current.y_min.min(point.y),
                x_max: current.x_max.max(point.x),
                y_max: current.y_max.max(point.y),
            },
            None => QuadBounds {
                x_min: point.x,
                y_min: point.y,
                x_max: point.x,
                y_max: point.y,
            },
        });
    }
    result
}

/// Объединение границ; `None` — если обе границы пусты.
pub fn union_bounds(a: Option<QuadBounds>, b: Option<QuadBounds>) -> Option<QuadBounds> {
    match (a, b) {
        (Some(a), Some(b)) => Some(QuadBounds {
            x_min: a.x_min.min(b.x_min),
            y_min: a.y_min.min(b.y_min),
            x_max: a.x_max.max(b.x_max),
            y_max: a.y_max.max(b.y_max),
        }),
        (Some(a), None) => Some(a),
        (None, b) => b,
    }
}
