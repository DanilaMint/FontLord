//! Проверка самоперекрывающегося росчерка кисти: область перекрытия не
//! должна вычитаться из штриха (в ней не должно быть дыр).

use fontlord_core::geometry::Point;
use fontlord_core::tools::brush::stroke_outline;

/// Намотка контура в точке по правилу nonzero.
fn winding_at(contours: &[Vec<Point>], point: Point) -> i32 {
    contours
        .iter()
        .map(|contour| winding_of(contour, point))
        .sum()
}

/// Намотка одного замкнутого контура в точке.
fn winding_of(contour: &[Point], point: Point) -> i32 {
    let mut winding = 0;
    for index in 0..contour.len() {
        let a = contour[index];
        let b = contour[(index + 1) % contour.len()];
        let cross = (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y);
        if a.y <= point.y {
            if b.y > point.y && cross > 0.0 {
                winding += 1;
            }
        } else if b.y <= point.y && cross < 0.0 {
            winding -= 1;
        }
    }
    winding
}

/// Точки пересечения росчерка «X» из двух диагоналей.
const CROSSING_POINTS: [Point; 4] = [
    Point::new(0.0, 0.0),
    Point::new(200.0, 0.0),
    Point::new(0.0, 200.0),
    Point::new(200.0, 200.0),
];

/// Ширина росчерка в тесте.
const WIDTH: f32 = 40.0;

/// Контуры росчерка, приведённые к ломаным.
fn stroke_contours(points: &[Point], width: f32) -> Vec<Vec<Point>> {
    stroke_outline(points, width)
        .flatten(64)
        .into_iter()
        .filter(|contour| contour.len() >= 3)
        .collect()
}

/// Расстояние от точки до отрезка.
fn distance_to_segment(point: Point, a: Point, b: Point) -> f32 {
    point.distance_to_segment(a, b)
}

/// Проверяет, что в точке перекрестья намотка ненулевая.
#[test]
fn crossing_stroke_has_no_hole_at_intersection() {
    let contours = stroke_contours(&CROSSING_POINTS, WIDTH);
    assert!(!contours.is_empty(), "росчерк даёт контуры");

    // Точки вокруг места пересечения двух штрихов.
    let center = Point::new(100.0, 100.0);
    let mut empty = 0;
    for step in -6..=6 {
        for other in -6..=6 {
            let probe = Point::new(center.x + step as f32 * 2.0, center.y + other as f32 * 2.0);
            let inside_stroke =
                distance_to_segment(probe, Point::new(0.0, 0.0), Point::new(200.0, 200.0))
                    < WIDTH / 2.0
                    || distance_to_segment(probe, Point::new(200.0, 0.0), Point::new(0.0, 200.0))
                        < WIDTH / 2.0;
            if !inside_stroke {
                continue;
            }
            if winding_at(&contours, probe) == 0 {
                empty += 1;
            }
        }
    }
    assert_eq!(empty, 0, "в области перекрытия не должно быть пустых точек");
}

/// Проверяет, что простой росчерк остаётся одним контуром.
#[test]
fn simple_stroke_is_single_contour() {
    let points = [Point::new(0.0, 0.0), Point::new(100.0, 0.0)];
    let path = stroke_outline(&points, 20.0);
    assert_eq!(
        path.contours.len(),
        1,
        "росчерк без пересечения — один контур"
    );
}

/// Проверяет, что росчерк, проходящий по уже нарисованному месту, не
/// оставляет дыр в области наложения.
#[test]
fn stroke_overlapping_itself_has_no_hole() {
    // Росчерк идёт вперёд, разворачивается и проходит по тому же месту.
    let points = [
        Point::new(0.0, 0.0),
        Point::new(200.0, 0.0),
        Point::new(0.0, 0.0),
        Point::new(200.0, 0.0),
    ];
    let contours = stroke_contours(&points, WIDTH);
    assert!(!contours.is_empty(), "росчерк даёт контуры");

    let mut empty = 0;
    for step in 0..40 {
        let probe = Point::new(20.0 + step as f32 * 4.0, 0.0);
        if winding_at(&contours, probe) == 0 {
            empty += 1;
        }
    }
    assert_eq!(empty, 0, "в наложенной части штриха не должно быть дыр");
}

/// Проверяет, что длинный «прыгающий» росчерк не переполняет стек.
///
/// Разбор самоперекрывающейся ломаной идёт без рекурсии: рекурсивный вариант
/// на таком росчерке переполнял стек.
#[test]
fn dense_scribble_does_not_overflow_the_stack() {
    let points: Vec<Point> = (0..2_000)
        .map(|index| {
            let t = index as f32;
            Point::new(
                (t * 0.37).sin() * 300.0 + (t * 0.11).cos() * 120.0,
                (t * 0.29).cos() * 280.0 + (t * 0.13).sin() * 140.0,
            )
        })
        .collect();

    let path = stroke_outline(&points, 30.0);
    assert!(!path.contours.is_empty(), "росчерк даёт контуры");
    assert!(
        path.contours.len() <= 128,
        "число частей ограничено, а не растёт бесконечно: {}",
        path.contours.len()
    );
}
