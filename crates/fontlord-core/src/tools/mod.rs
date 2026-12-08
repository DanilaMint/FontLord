//! Инструменты рисования и их настройки.

pub mod brush;
pub mod hittest;
pub mod optimize;
pub mod shapes;

use serde::{Deserialize, Serialize};

use crate::geometry::Point;

/// Инструмент рисования.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    /// Выбор и перемещение готовых объектов.
    Cursor,
    /// Рисование росчерком.
    Brush,
    /// Удаление объектов.
    Eraser,
    /// Прямая линия.
    Line,
    /// Круг.
    Circle,
    /// Прямоугольник.
    Rectangle,
    /// Треугольник.
    Triangle,
    /// Редактирование опорных точек кривых.
    Bezier,
    /// Масштабирование холста.
    Zoom,
    /// Масштабирование и поворот выделенных объектов.
    Transform,
}

/// Режим оптимизации росчерка кисти.
///
/// Оптимизатор убирает лишние точки ломаной и сглаживает дрожание мыши:
/// агрессивный режим может потерять мелкие детали.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationMode {
    /// Без оптимизации: точки сохраняются как есть.
    None,
    /// Стандартный режим: умеренное сглаживание и упрощение.
    #[default]
    Balanced,
    /// Максимальное сглаживание и упрощение, возможна потеря деталей.
    Aggressive,
}

/// Настройки кисти.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrushSettings {
    /// Ширина кисти в единицах шрифта.
    pub width: f32,
    /// Сглаживание ввода: сколько соседних точек усреднять (0 — без сглаживания).
    pub smoothing: u32,
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self {
            width: 40.0,
            smoothing: 2,
        }
    }
}

impl BrushSettings {
    /// Ширина кисти, ограниченная разумным диапазоном.
    pub fn clamped_width(width: f32) -> f32 {
        width.clamp(1.0, 500.0)
    }
}

/// Состояние рисования: активный инструмент и настройки кисти.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolState {
    pub active: Tool,
    pub brush: BrushSettings,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            active: Tool::Brush,
            brush: BrushSettings::default(),
        }
    }
}

/// Сглаживание ввода кисти: усреднение соседних точек.
pub fn smooth_points(points: &[Point], smoothing: u32) -> Vec<Point> {
    if smoothing == 0 || points.len() < 3 {
        return points.to_vec();
    }

    let radius = smoothing as usize;
    let mut result = Vec::with_capacity(points.len());
    for index in 0..points.len() {
        // Крайние точки не сглаживаются: иначе росчерк смещается на концах.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_averages_neighbours() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(20.0, 10.0),
            Point::new(30.0, 0.0),
        ];
        let smoothed = smooth_points(&points, 1);
        assert_eq!(smoothed.len(), points.len());
        // Крайние точки не сглаживаются, средние усредняются с соседями.
        assert_eq!(smoothed[0], Point::new(0.0, 0.0));
        assert_eq!(smoothed[3], Point::new(30.0, 0.0));
        assert!((smoothed[1].y - 3.333_333).abs() < 0.01);
        assert!((smoothed[2].y - 3.333_333).abs() < 0.01);
    }

    #[test]
    fn smoothing_without_neighbours_returns_input() {
        let points = [Point::new(0.0, 0.0), Point::new(1.0, 1.0)];
        assert_eq!(smooth_points(&points, 2), points.to_vec());
    }

    #[test]
    fn brush_width_is_clamped() {
        assert_eq!(BrushSettings::clamped_width(0.0), 1.0);
        assert_eq!(BrushSettings::clamped_width(1000.0), 500.0);
        assert_eq!(BrushSettings::clamped_width(40.0), 40.0);
    }
}
