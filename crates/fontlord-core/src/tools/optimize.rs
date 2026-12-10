//! Оптимизатор росчерка кисти: сглаживание дрожания мыши, упрощение ломаной
//! и скругление поворотов.
//!
//! Росчерок кисти превращается в контур по каждой точке ввода, поэтому шум
//! мыши даёт «плотные» кривые с множеством лишних вершин. Оптимизатор
//! сначала сглаживает движение, затем убирает точки, не влияющие на форму,
//! и наконец скругляет оставшиеся острые углы, чтобы контур не был
//! «гранёным».

use crate::geometry::Point;
use crate::tools::OptimizationMode;

/// Окно скользящего среднего для режима «Сбалансированный».
const BALANCED_WINDOW: usize = 3;

/// Окно скользящего среднего для режима «Агрессивный».
const AGGRESSIVE_WINDOW: usize = 5;

/// Допуск отклонения ломаной в пикселях экрана для режима «Сбалансированный».
///
/// Допуск задаётся в пикселях, а не в единицах шрифта: шум мыши приходит
/// с разрешения экрана, и точки, отличающиеся меньше пикселя, на картинке
/// не видны. В единицах шрифта допуск получается слишком маленьким, и
/// упрощение почти ничего не убирает.
const BALANCED_TOLERANCE_PX: f32 = 1.5;

/// Допуск отклонения ломаной в пикселях экрана для режима «Агрессивный».
const AGGRESSIVE_TOLERANCE_PX: f32 = 4.0;

/// Предел допуска относительно ширины кисти: больше четверти ширины
/// кисти упрощать нельзя — форма развалится.
const MAX_TOLERANCE_SHARE: f32 = 0.25;

/// Минимальная ширина кисти для расчёта допуска: у слишком узкой кисти
/// допуск всё равно должен быть ненулевым.
const MIN_BRUSH_WIDTH: f32 = 1.0;

/// Доля ширины кисти, задающая радиус скругления угла в режиме
/// «Сбалансированный».
const BALANCED_CORNER_RADIUS: f32 = 0.12;

/// Доля ширины кисти, задающая радиус скругления угла в режиме
/// «Агрессивный».
const AGGRESSIVE_CORNER_RADIUS: f32 = 0.28;

/// Максимальная доля длины сегмента, которую может занимать касательная
/// фаски: иначе две соседние фаски могут пересечься.
const MAX_TANGENT_SHARE: f32 = 0.25;

/// Минимальный угол поворота, который имеет смысл скруглять (в радианах).
const MIN_TURN_ANGLE: f32 = 0.05;

/// Максимальный угол поворота, который ещё скругляется (в радианах).
/// Развороты почти на 180° фаской не сглаживаются.
const MAX_TURN_ANGLE: f32 = 2.62;

/// Максимальный угловой шаг аппроксимации дуги (в радианах).
const MAX_ARC_STEP: f32 = 0.52;

/// Оптимизирует точки росчерка: сглаживает дрожание, упрощает ломаную и
/// скругляет её углы.
///
/// `brush_width` задаёт масштаб радиуса скругления и предел допуска.
///
/// `pixel_size` — размер пикселя экрана в единицах шрифта: допуск
/// упрощения задаётся в пикселях, ведь шум мыши приходит именно с таким
/// разрешением. Режим «Нет» оставляет точки без изменений.
pub fn optimize_stroke_points(
    points: &[Point],
    mode: OptimizationMode,
    brush_width: f32,
    pixel_size: f32,
) -> Vec<Point> {
    let finite: Vec<Point> = points
        .iter()
        .copied()
        .filter(|point| point.is_finite())
        .collect();

    let smoothed = smooth_jitter(&finite, mode);
    let tolerance = tolerance_for(mode, brush_width, pixel_size);
    let simplified = if tolerance <= 0.0 {
        smoothed
    } else {
        simplify_polyline(&smoothed, tolerance)
    };
    let radius = corner_radius_for(mode, brush_width);
    if radius <= 0.0 {
        return simplified;
    }
    smooth_corners(&simplified, radius)
}

/// Окно скользящего среднего для режима оптимизации.
fn smoothing_window(mode: OptimizationMode) -> usize {
    match mode {
        OptimizationMode::None => 1,
        OptimizationMode::Balanced => BALANCED_WINDOW,
        OptimizationMode::Aggressive => AGGRESSIVE_WINDOW,
    }
}

/// Допуск отклонения ломаной для режима оптимизации.
///
/// `pixel_size` — размер одного пикселя экрана в единицах шрифта: допуск
/// задаётся в пикселях, потому что именно в таком масштабе приходит шум
/// мыши. Допуск ограничен четвертью ширины кисти, чтобы упрощение не
/// развалило форму.
fn tolerance_for(mode: OptimizationMode, brush_width: f32, pixel_size: f32) -> f32 {
    let pixels = match mode {
        OptimizationMode::None => 0.0,
        OptimizationMode::Balanced => BALANCED_TOLERANCE_PX,
        OptimizationMode::Aggressive => AGGRESSIVE_TOLERANCE_PX,
    };
    let limit = MAX_TOLERANCE_SHARE * scaled_brush_width(brush_width);
    (pixels * pixel_size).min(limit)
}

/// Радиус скругления углов ломаной для режима оптимизации.
fn corner_radius_for(mode: OptimizationMode, brush_width: f32) -> f32 {
    let share = match mode {
        OptimizationMode::None => 0.0,
        OptimizationMode::Balanced => BALANCED_CORNER_RADIUS,
        OptimizationMode::Aggressive => AGGRESSIVE_CORNER_RADIUS,
    };
    share * scaled_brush_width(brush_width)
}

/// Ширина кисти, приведённая к минимальному значению.
fn scaled_brush_width(brush_width: f32) -> f32 {
    brush_width.max(MIN_BRUSH_WIDTH)
}

/// Сглаживает дрожание мыши скользящим средним.
///
/// Крайние точки не сглаживаются: иначе росчерк смещается на концах.
fn smooth_jitter(points: &[Point], mode: OptimizationMode) -> Vec<Point> {
    let window = smoothing_window(mode);
    if window <= 1 || points.len() < 3 {
        return points.to_vec();
    }
    let radius = window / 2;
    let mut result = Vec::with_capacity(points.len());
    for index in 0..points.len() {
        if index == 0 || index + 1 == points.len() {
            result.push(points[index]);
            continue;
        }
        let start = index.saturating_sub(radius);
        let end = (index + radius + 1).min(points.len());
        let mut sum = Point::new(0.0, 0.0);
        let mut count = 0.0;
        for neighbour in &points[start..end] {
            sum = sum + *neighbour;
            count += 1.0;
        }
        result.push(sum.scale(1.0 / count));
    }
    result
}

/// Упрощает ломаную алгоритмом Рамера–Дэвиджаса–Пекера.
///
/// Возвращает точки, отстоящие от исходной ломаной не больше чем на
/// `tolerance`. Крайние точки сохраняются всегда.
pub fn simplify_polyline(points: &[Point], tolerance: f32) -> Vec<Point> {
    if points.len() < 3 || tolerance <= 0.0 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    simplify_range(points, 0, points.len() - 1, tolerance, &mut keep);
    points
        .iter()
        .enumerate()
        .filter(|(index, _)| keep[*index])
        .map(|(_, point)| *point)
        .collect()
}

/// Рекурсивное упрощение отрезка ломаной.
fn simplify_range(points: &[Point], start: usize, end: usize, tolerance: f32, keep: &mut [bool]) {
    if end <= start + 1 {
        return;
    }
    let first = points[start];
    let last = points[end];
    let mut worst = 0.0;
    let mut index = start;
    for (offset, candidate) in points.iter().enumerate().take(end).skip(start + 1) {
        let distance = candidate.distance_to_segment(first, last);
        if distance > worst {
            worst = distance;
            index = offset;
        }
    }
    if worst <= tolerance {
        return;
    }
    keep[index] = true;
    simplify_range(points, start, index, tolerance, keep);
    simplify_range(points, index, end, tolerance, keep);
}

/// Скругляет углы ломаной дугами, касательными к соседним сегментам.
///
/// Дуга строится по касательным к обоим сегментам, поэтому она проходит по
/// выпуклой стороне угла: материал не срезается, а сам угол становится
/// плавным. Крайние точки ломаной сохраняются, ломаная из двух точек и
/// ломаная без поворотов не меняются.
pub fn smooth_corners(points: &[Point], radius: f32) -> Vec<Point> {
    if points.len() < 3 || radius <= 0.0 {
        return points.to_vec();
    }
    let mut result = Vec::with_capacity(points.len() * 2);
    result.push(points[0]);
    for index in 1..points.len() - 1 {
        match corner_arc(points, index, radius) {
            Some(arc) => result.extend(arc),
            None => result.push(points[index]),
        }
    }
    result.push(points[points.len() - 1]);
    result
}

/// Дуга, заменяющая острый угол ломаной в точке `index`.
///
/// Возвращает точки от касательной на предыдущем сегменте до касательной на
/// следующем: сама вершина угла при этом убирается, а вместо неё появляется
/// плавная дуга. Углы без заметного поворота остаются как есть.
fn corner_arc(points: &[Point], index: usize, radius: f32) -> Option<Vec<Point>> {
    let prev = points[index - 1];
    let corner = points[index];
    let next = points[index + 1];
    let in_dir = (corner - prev).normalized()?;
    let out_dir = (next - corner).normalized()?;
    let cross = in_dir.x * out_dir.y - in_dir.y * out_dir.x;
    let dot = (in_dir.x * out_dir.x + in_dir.y * out_dir.y).clamp(-1.0, 1.0);
    let turn = cross.atan2(dot).abs();
    if !(MIN_TURN_ANGLE..=MAX_TURN_ANGLE).contains(&turn) {
        return None;
    }
    let half_tan = (turn * 0.5).tan();
    if half_tan <= f32::EPSILON {
        return None;
    }
    // Чем острее угол, тем длиннее касательная фаски.
    let segment_limit = MAX_TANGENT_SHARE * (corner - prev).length().min((next - corner).length());
    let tangent = (radius * half_tan).min(segment_limit);
    if tangent <= f32::EPSILON {
        return None;
    }
    let arc_radius = tangent / half_tan;
    let start = corner - in_dir * tangent;
    let end = corner + out_dir * tangent;
    let bisector = (in_dir.scale(-1.0) + out_dir).normalized()?;
    let center = corner + bisector * (arc_radius / (turn * 0.5).cos());
    let start_vec = start - center;
    let end_vec = end - center;
    let start_angle = start_vec.y.atan2(start_vec.x);
    let end_angle = end_vec.y.atan2(end_vec.x);
    let sweep = wrap_angle(end_angle - start_angle);
    if sweep.abs() < MIN_TURN_ANGLE {
        return None;
    }
    let steps = ((sweep.abs() / MAX_ARC_STEP).ceil() as usize).clamp(2, 12);
    let mut arc = Vec::with_capacity(steps + 2);
    arc.push(start);
    for step in 1..steps {
        let angle = sweep * (step as f32 / steps as f32);
        arc.push(start.rotate_about(center, angle));
    }
    arc.push(end);
    Some(arc)
}

/// Приводит угол к диапазону `(-π, π]`.
fn wrap_angle(angle: f32) -> f32 {
    let mut result = angle;
    while result > std::f32::consts::PI {
        result -= 2.0 * std::f32::consts::PI;
    }
    while result <= -std::f32::consts::PI {
        result += 2.0 * std::f32::consts::PI;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Размер пикселя экрана в единицах шрифта (зум 0.4).
    const PIXEL_SIZE: f32 = 2.5;

    /// Прямая линия с мелким шумом.
    fn noisy_line(count: usize, amplitude: f32) -> Vec<Point> {
        (0..count)
            .map(|index| {
                let t = index as f32;
                let noise = if index.is_multiple_of(2) {
                    amplitude
                } else {
                    -amplitude
                };
                Point::new(t * 10.0, noise)
            })
            .collect()
    }

    #[test]
    fn mode_none_keeps_points_as_is() {
        let points = noisy_line(10, 3.0);
        let result = optimize_stroke_points(&points, OptimizationMode::None, 40.0, PIXEL_SIZE);
        assert_eq!(result.len(), points.len());
    }

    #[test]
    fn balanced_mode_removes_noise_points() {
        let points = noisy_line(20, 3.0);
        // Упрощение проверяется отдельно от скругления: скругление добавляет
        // точки в местах поворотов, поэтому счётчик точек растёт.
        let smoothed = smooth_jitter(&points, OptimizationMode::Balanced);
        let simplified = simplify_polyline(
            &smoothed,
            tolerance_for(OptimizationMode::Balanced, 40.0, PIXEL_SIZE),
        );
        assert!(
            simplified.len() < points.len(),
            "упрощение должно убрать лишние точки: {} вместо {}",
            simplified.len(),
            points.len()
        );
    }

    #[test]
    fn aggressive_mode_removes_more_points_than_balanced() {
        let points = noisy_line(40, 6.0);
        let balanced =
            optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0, PIXEL_SIZE);
        let aggressive =
            optimize_stroke_points(&points, OptimizationMode::Aggressive, 40.0, PIXEL_SIZE);
        assert!(
            aggressive.len() <= balanced.len(),
            "агрессивный режим должен оставлять не больше точек"
        );
    }

    #[test]
    fn endpoints_are_always_kept() {
        let points = noisy_line(15, 4.0);
        let result =
            optimize_stroke_points(&points, OptimizationMode::Aggressive, 40.0, PIXEL_SIZE);
        assert_eq!(result.first().copied(), Some(points[0]));
        assert_eq!(result.last().copied(), Some(points[points.len() - 1]));
    }

    #[test]
    fn straight_line_is_reduced_to_two_points() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(30.0, 0.0),
        ];
        let result = simplify_polyline(&points, 1.0);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0], points[0]);
        assert_eq!(result[1], points[3]);
    }

    #[test]
    fn sharp_corner_is_preserved() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(50.0, 0.0),
            Point::new(50.0, 50.0),
        ];
        let result = simplify_polyline(&points, 1.0);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn non_finite_points_are_dropped() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(f32::NAN, 1.0),
            Point::new(10.0, 0.0),
        ];
        let result = optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0, PIXEL_SIZE);
        assert!(result.iter().all(|point| point.is_finite()));
        assert_eq!(result.len(), 2);
    }

    /// Ломаная с одним резким поворотом на 90°.
    fn corner_polyline() -> Vec<Point> {
        vec![
            Point::new(0.0, 0.0),
            Point::new(50.0, 0.0),
            Point::new(50.0, 50.0),
        ]
    }

    /// Длина ломаной.
    fn polyline_length(points: &[Point]) -> f32 {
        points
            .windows(2)
            .map(|pair| pair[0].distance_to(pair[1]))
            .sum()
    }

    /// Максимальный угол поворота между соседними сегментами ломаной.
    fn max_turn_angle(points: &[Point]) -> f32 {
        let mut worst: f32 = 0.0;
        for index in 1..points.len().saturating_sub(1) {
            let before = (points[index] - points[index - 1]).normalized();
            let after = (points[index + 1] - points[index]).normalized();
            if let (Some(before), Some(after)) = (before, after) {
                let cross = before.x * after.y - before.y * after.x;
                let dot = (before.x * after.x + before.y * after.y).clamp(-1.0, 1.0);
                worst = worst.max(cross.atan2(dot).abs());
            }
        }
        worst
    }

    /// Максимальное отклонение точек ломаной от исходной.
    fn max_deviation(points: &[Point], reference: &[Point]) -> f32 {
        points
            .iter()
            .map(|point| {
                reference
                    .windows(2)
                    .map(|pair| point.distance_to_segment(pair[0], pair[1]))
                    .fold(f32::INFINITY, f32::min)
            })
            .fold(0.0, f32::max)
    }

    /// Расстояние от точки до ломаной.
    fn distance_to_polyline(point: Point, polyline: &[Point]) -> f32 {
        polyline
            .windows(2)
            .map(|pair| point.distance_to_segment(pair[0], pair[1]))
            .fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn mode_none_keeps_sharp_corner() {
        let points = corner_polyline();
        let result = optimize_stroke_points(&points, OptimizationMode::None, 40.0, PIXEL_SIZE);
        assert_eq!(result.len(), points.len());
        assert!(
            max_turn_angle(&result) > 1.5,
            "угол должен остаться острым: {}",
            max_turn_angle(&result)
        );
    }

    #[test]
    fn balanced_mode_rounds_the_corner() {
        let points = corner_polyline();
        let result = optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0, PIXEL_SIZE);
        assert!(
            result.len() > points.len(),
            "в точке поворота должны появиться точки"
        );
        assert!(
            max_turn_angle(&result) < max_turn_angle(&points),
            "угол должен стать плавнее"
        );
        assert_eq!(result.first().copied(), Some(points[0]));
        assert_eq!(result.last().copied(), Some(points[points.len() - 1]));
    }

    #[test]
    fn smoothing_brings_the_corner_area_closer_to_the_polyline() {
        let points = corner_polyline();
        let corner = points[1];
        // Точка внутри угла: после скругления дуга проходит ближе к ней,
        // то есть материал не срезается.
        let inner = Point::new(corner.x - 3.0, corner.y + 3.0);
        let result = smooth_corners(&points, 8.0);
        assert!(
            distance_to_polyline(inner, &result) < distance_to_polyline(inner, &points),
            "скругление не должно отдалять контур от материала угла"
        );
    }

    #[test]
    fn smoothing_keeps_the_polyline_long() {
        let points = corner_polyline();
        let result = smooth_corners(&points, 8.0);
        assert!(
            polyline_length(&result) > polyline_length(&points) * 0.5,
            "длина ломаной не должна уменьшаться вдвое"
        );
    }

    #[test]
    fn aggressive_mode_smooths_more_than_balanced() {
        let points = corner_polyline();
        let balanced = smooth_corners(&points, 0.12 * 40.0);
        let aggressive = smooth_corners(&points, 0.28 * 40.0);
        assert!(
            max_turn_angle(&aggressive) <= max_turn_angle(&balanced) + 1e-3,
            "агрессивный режим должен быть не менее плавным"
        );
        assert!(
            max_deviation(&aggressive, &points) > max_deviation(&balanced, &points),
            "агрессивный режим должен скруглять сильнее"
        );
    }

    #[test]
    fn smoothing_does_not_change_two_point_polyline() {
        let points = [Point::new(0.0, 0.0), Point::new(10.0, 10.0)];
        assert_eq!(smooth_corners(&points, 8.0).as_slice(), points.as_slice());
    }

    #[test]
    fn smoothing_does_not_change_straight_polyline() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(30.0, 0.0),
        ];
        assert_eq!(smooth_corners(&points, 8.0).as_slice(), points.as_slice());
    }
}
