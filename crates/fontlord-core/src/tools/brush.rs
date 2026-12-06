//! Кисть: построение замкнутого контура по ломаной росчерка.
//!
//! Росчерк кисти — единый объект глифа. При завершении рисования ломаная
//! превращается в замкнутый контур: по одной стороне идём вперёд, по другой
//! возвращаемся, наконечники скругляются полукругом.

use rayon::prelude::*;

use crate::geometry::{Contour, Path, Point, Segment};

/// Минимальное расстояние между точками ломаной (в единицах шрифта).
const MIN_POINT_DISTANCE: f32 = 0.5;

/// Коэффициент аппроксимации дуги в 90° кубической кривой (4/3 · tan(π/8)).
const ARC_KAPPA: f32 = 0.552_284_8;

/// Порог числа точек росчерка, начиная с которого контур строится параллельно.
const PARALLEL_MIN_POINTS: usize = 1024;

/// Минимальное число элементов в одной задаче rayon.
///
/// Ограничение размера задач снижает накладные расходы на планирование:
/// слишком мелкие задачи съедают больше времени, чем экономят.
const PARALLEL_CHUNK: usize = 64;

/// Построение замкнутого контура кисти по точкам росчерка.
///
/// Ширина кисти задаётся в единицах шрифта. Пустая ломаная даёт пустой путь.
///
/// Длинные росчерки обрабатываются параллельно: смещённые стороны ломаной
/// считаются одним проходом. Результат бит-в-бит совпадает с последовательным
/// вариантом [`stroke_outline_sequential`].
pub fn stroke_outline(points: &[Point], width: f32) -> Path {
    stroke_outline_impl(points, width, true)
}

/// Последовательный вариант [`stroke_outline`] — эталон для тестов и бенчмарков.
pub fn stroke_outline_sequential(points: &[Point], width: f32) -> Path {
    stroke_outline_impl(points, width, false)
}

/// Общая реализация построения контура кисти.
///
/// `parallel` разрешает распараллелить независимые части расчёта.
fn stroke_outline_impl(points: &[Point], width: f32, parallel: bool) -> Path {
    let points = simplify(points);
    let half_width = width * 0.5;

    if half_width <= 0.0 || points.is_empty() {
        return Path::new();
    }

    if points.len() == 1 {
        return disc(points[0], half_width);
    }

    let use_parallel = parallel && points.len() >= PARALLEL_MIN_POINTS;
    // Смещённые стороны считаются одним проходом: переход в пул потоков
    // дороже самой работы, поэтому параллельных проходов должно быть мало.
    let sides = side_points(&points, half_width, use_parallel);

    let first_normal = normal_at(&points, 0);
    let start_direction = direction_at(&points, 0);
    let turn_sign = -turn_sign(&start_direction, &first_normal);

    let mut contour = Contour::new(sides[0].0);
    // Левая сторона: от начала к концу.
    contour
        .segments
        .extend(sides[1..].iter().map(|side| Segment::Line(side.0)));
    // Полукруг на конце.
    let end_angle = angle_of(normal_at(&points, points.len() - 1));
    contour.segments.extend(arc_segments(
        points[points.len() - 1],
        half_width,
        end_angle,
        turn_sign,
    ));
    // Правая сторона: от конца к началу.
    contour.segments.extend(
        sides[..sides.len() - 1]
            .iter()
            .rev()
            .map(|side| Segment::Line(side.1)),
    );
    // Полукруг в начале.
    let start_angle = angle_of(first_normal) + std::f32::consts::PI;
    contour
        .segments
        .extend(arc_segments(points[0], half_width, start_angle, turn_sign));
    contour.closed = true;

    Path {
        contours: vec![contour],
    }
}

/// Смещённые стороны росчерка: пара (левая точка, правая точка) для каждой
/// точки ломаной.
///
/// Значение каждой точки не зависит от соседних, поэтому весь расчёт
/// выполняется одним параллельным проходом.
fn side_points(points: &[Point], half_width: f32, parallel: bool) -> Vec<(Point, Point)> {
    if parallel {
        points
            .par_iter()
            .with_min_len(PARALLEL_CHUNK)
            .enumerate()
            .map(|(index, point)| {
                let normal = normal_at(points, index);
                (*point + normal * half_width, *point - normal * half_width)
            })
            .collect()
    } else {
        (0..points.len())
            .map(|index| {
                let normal = normal_at(points, index);
                (
                    points[index] + normal * half_width,
                    points[index] - normal * half_width,
                )
            })
            .collect()
    }
}

/// Круглая форма (диск) заданного радиуса.
pub fn disc(center: Point, radius: f32) -> Path {
    if radius <= 0.0 {
        return Path::new();
    }

    // Стандартная аппроксимация круга четырьмя кубическими кривыми.
    let k = radius * ARC_KAPPA;
    let mut contour = Contour::new(center + Point::new(radius, 0.0));
    contour.segments.push(Segment::Cubic(
        center + Point::new(radius, k),
        center + Point::new(k, radius),
        center + Point::new(0.0, radius),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-k, radius),
        center + Point::new(-radius, k),
        center + Point::new(-radius, 0.0),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(-radius, -k),
        center + Point::new(-k, -radius),
        center + Point::new(0.0, -radius),
    ));
    contour.segments.push(Segment::Cubic(
        center + Point::new(k, -radius),
        center + Point::new(radius, -k),
        center + Point::new(radius, 0.0),
    ));
    contour.closed = true;

    Path {
        contours: vec![contour],
    }
}

/// Удаление точек, слишком близких к предыдущей.
fn simplify(points: &[Point]) -> Vec<Point> {
    let mut result: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if !point.is_finite() {
            continue;
        }
        match result.last() {
            Some(last) if last.distance_to(*point) < MIN_POINT_DISTANCE => continue,
            _ => result.push(*point),
        }
    }
    result
}

/// Нормаль в точке ломаной с заданным индексом.
///
/// В точках поворота — биссектриса нормалей соседних сторон.
fn normal_at(points: &[Point], index: usize) -> Point {
    let count = points.len();
    let previous = if index == 0 {
        None
    } else {
        Some(direction_at(points, index - 1))
    };
    let next = if index + 1 >= count {
        None
    } else {
        Some(direction_at(points, index))
    };
    match (previous, next) {
        (Some(prev), Some(next)) => {
            let first = prev.perpendicular();
            let second = next.perpendicular();
            let sum = first + second;
            sum.normalized().unwrap_or(first)
        }
        (Some(prev), None) => prev.perpendicular(),
        (None, Some(next)) => next.perpendicular(),
        (None, None) => Point::new(0.0, 1.0),
    }
}

/// Направление движения в указанной точке ломаной.
fn direction_at(points: &[Point], index: usize) -> Point {
    let current = points[index];
    let next = if index + 1 < points.len() {
        points[index + 1]
    } else {
        current
    };
    let previous = if index > 0 {
        points[index - 1]
    } else {
        current
    };

    let forward = next - current;
    if forward.length() > f32::EPSILON {
        return forward.normalized().unwrap_or(Point::new(1.0, 0.0));
    }
    let backward = current - previous;
    backward.normalized().unwrap_or(Point::new(1.0, 0.0))
}

/// Знак поворота между направлением и нормалью.
fn turn_sign(direction: &Point, normal: &Point) -> f32 {
    let cross = direction.x * normal.y - direction.y * normal.x;
    if cross >= 0.0 { 1.0 } else { -1.0 }
}

/// Угол направления нормали.
fn angle_of(normal: Point) -> f32 {
    normal.y.atan2(normal.x)
}

/// Два кубических сегмента дуги в 90° с заданным знаком направления.
fn arc_segments(center: Point, radius: f32, start_angle: f32, sign: f32) -> Vec<Segment> {
    let step = sign * std::f32::consts::FRAC_PI_2;
    let mut segments = Vec::with_capacity(2);
    for index in 0..2 {
        let from_angle = start_angle + step * index as f32;
        let to_angle = from_angle + step;
        segments.push(cubic_arc(center, radius, from_angle, to_angle, sign));
    }
    segments
}

/// Кубическая аппроксимация дуги (угол не больше 90°).
///
/// `sign` задаёт направление обхода: `1` — угол растёт, `-1` — убывает.
fn cubic_arc(center: Point, radius: f32, from_angle: f32, to_angle: f32, sign: f32) -> Segment {
    let start = center + Point::new(from_angle.cos(), from_angle.sin()) * radius;
    let end = center + Point::new(to_angle.cos(), to_angle.sin()) * radius;
    let start_tangent = tangent(from_angle, sign);
    let end_tangent = tangent(to_angle, sign);
    let handle = radius * ARC_KAPPA;
    Segment::Cubic(
        start + start_tangent * handle,
        end - end_tangent * handle,
        end,
    )
}

/// Единичная касательная к окружности в направлении обхода.
fn tangent(angle: f32, sign: f32) -> Point {
    Point::new(-angle.sin() * sign, angle.cos() * sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle_area(radius: f32) -> f32 {
        std::f32::consts::PI * radius * radius
    }

    #[test]
    fn disc_area_matches_circle() {
        let path = disc(Point::new(0.0, 0.0), 100.0);
        let area = path.signed_area(128).abs();
        assert!(
            (area - circle_area(100.0)).abs() / circle_area(100.0) < 0.001,
            "площадь диска {area} должна быть близка к {}",
            circle_area(100.0)
        );
    }

    #[test]
    fn stroke_of_single_point_is_a_disc() {
        let path = stroke_outline(&[Point::new(10.0, 10.0)], 40.0);
        assert_eq!(path.contours.len(), 1);
        assert!(path.contours[0].closed);
        let area = path.signed_area(128).abs();
        assert!((area - circle_area(20.0)).abs() / circle_area(20.0) < 0.001);
    }

    #[test]
    fn stroke_width_defines_the_outline_size() {
        let points = [Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
        let path = stroke_outline(&points, 20.0);
        let bounds = path.bounds().expect("границы вычисляются");
        assert!((bounds.min.x - -10.0).abs() < 0.5);
        assert!((bounds.max.x - 110.0).abs() < 0.5);
        assert!((bounds.height() - 20.0).abs() < 0.5);
    }

    #[test]
    fn stroke_of_straight_line_has_expected_area() {
        let points = [Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
        let path = stroke_outline(&points, 20.0);
        let area = path.signed_area(128).abs();
        // Прямоугольник 100×20 плюс два полукруга радиуса 10.
        let expected = 100.0 * 20.0 + std::f32::consts::PI * 10.0 * 10.0;
        assert!(
            (area - expected).abs() / expected < 0.01,
            "площадь {area} должна быть близка к {expected}"
        );
    }

    #[test]
    fn empty_stroke_gives_empty_path() {
        assert!(stroke_outline(&[], 10.0).is_empty());
        assert!(stroke_outline(&[Point::new(0.0, 0.0)], 0.0).is_empty());
    }

    #[test]
    fn duplicate_points_do_not_break_the_outline() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(50.0, 0.0),
            Point::new(50.0, 0.0),
        ];
        let path = stroke_outline(&points, 10.0);
        assert_eq!(path.contours.len(), 1);
        assert!(path.bounds().is_some());
    }

    /// Детерминированный росчерок из заданного числа точек.
    fn stroke_points(count: usize) -> Vec<Point> {
        (0..count)
            .map(|index| {
                let t = index as f32;
                Point::new(t * 1.5, (t * 0.25).sin() * 20.0)
            })
            .collect()
    }

    #[test]
    fn parallel_stroke_matches_sequential_bit_for_bit() {
        let points = stroke_points(1_000);
        let parallel = stroke_outline(&points, 24.0);
        let sequential = stroke_outline_sequential(&points, 24.0);
        assert_eq!(parallel, sequential);
    }

    #[test]
    fn short_stroke_matches_sequential_bit_for_bit() {
        let points = stroke_points(10);
        assert_eq!(
            stroke_outline(&points, 24.0),
            stroke_outline_sequential(&points, 24.0)
        );
    }
}
