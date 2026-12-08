//! Оптимизатор росчерка кисти: сглаживание дрожания мыши и упрощение ломаной.
//!
//! Росчерок кисти превращается в контур по каждой точке ввода, поэтому шум
//! мыши даёт «плотные» кривые с множеством лишних вершин. Оптимизатор
//! сначала сглаживает движение, затем убирает точки, не влияющие на форму.

use crate::geometry::Point;
use crate::tools::OptimizationMode;

/// Окно скользящего среднего для режима «Сбалансированный».
const BALANCED_WINDOW: usize = 3;

/// Окно скользящего среднего для режима «Агрессивный».
const AGGRESSIVE_WINDOW: usize = 5;

/// Доля ширины кисти, допустимая как отклонение ломаной в режиме
/// «Сбалансированный».
const BALANCED_TOLERANCE: f32 = 0.015;

/// Доля ширины кисти, допустимая как отклонение ломаной в режиме
/// «Агрессивный».
const AGGRESSIVE_TOLERANCE: f32 = 0.04;

/// Минимальная ширина кисти для расчёта допуска: у слишком узкой кисти
/// допуск всё равно должен быть ненулевым.
const MIN_BRUSH_WIDTH: f32 = 1.0;

/// Оптимизирует точки росчерка: сглаживает дрожание и упрощает ломаную.
///
/// `brush_width` задаёт масштаб допуска: чем шире кисть, тем больше
/// отклонение формы, которое допустимо. Режим «Нет» оставляет точки без
/// изменений.
pub fn optimize_stroke_points(
    points: &[Point],
    mode: OptimizationMode,
    brush_width: f32,
) -> Vec<Point> {
    let finite: Vec<Point> = points
        .iter()
        .copied()
        .filter(|point| point.is_finite())
        .collect();

    let smoothed = smooth_jitter(&finite, mode);
    let tolerance = tolerance_for(mode, brush_width);
    if tolerance <= 0.0 {
        return smoothed;
    }
    simplify_polyline(&smoothed, tolerance)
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
fn tolerance_for(mode: OptimizationMode, brush_width: f32) -> f32 {
    let share = match mode {
        OptimizationMode::None => 0.0,
        OptimizationMode::Balanced => BALANCED_TOLERANCE,
        OptimizationMode::Aggressive => AGGRESSIVE_TOLERANCE,
    };
    share * brush_width.max(MIN_BRUSH_WIDTH)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Прямая линия с мелким шумом.
    fn noisy_line(count: usize, amplitude: f32) -> Vec<Point> {
        (0..count)
            .map(|index| {
                let t = index as f32;
                let noise = if index % 2 == 0 {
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
        let result = optimize_stroke_points(&points, OptimizationMode::None, 40.0);
        assert_eq!(result.len(), points.len());
    }

    #[test]
    fn balanced_mode_removes_noise_points() {
        let points = noisy_line(20, 3.0);
        let result = optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0);
        assert!(
            result.len() < points.len(),
            "упрощение должно убрать лишние точки: {} вместо {}",
            result.len(),
            points.len()
        );
    }

    #[test]
    fn aggressive_mode_removes_more_points_than_balanced() {
        let points = noisy_line(40, 6.0);
        let balanced = optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0);
        let aggressive = optimize_stroke_points(&points, OptimizationMode::Aggressive, 40.0);
        assert!(
            aggressive.len() <= balanced.len(),
            "агрессивный режим должен оставлять не больше точек"
        );
    }

    #[test]
    fn endpoints_are_always_kept() {
        let points = noisy_line(15, 4.0);
        let result = optimize_stroke_points(&points, OptimizationMode::Aggressive, 40.0);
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
        let result = optimize_stroke_points(&points, OptimizationMode::Balanced, 40.0);
        assert!(result.iter().all(|point| point.is_finite()));
        assert_eq!(result.len(), 2);
    }
}
