//! Попадание по элементам глифа: выбор объекта и работа ластика.

use crate::document::Element;
use crate::geometry::{Path, Point};

/// Число шагов аппроксимации кривых при проверке попадания.
const FLATTEN_STEPS: u32 = 8;

/// Попадает ли точка по элементу.
///
/// Замкнутый контур считается заполненным: точка внутри него — попадание.
/// Для незамкнутых контуров проверяется расстояние до кривой.
pub fn hit_test_element(element: &Element, point: Point, tolerance: f32) -> bool {
    hit_test_path(&element.path, point, tolerance)
}

/// Попадает ли точка по пути.
pub fn hit_test_path(path: &Path, point: Point, tolerance: f32) -> bool {
    for contour in &path.contours {
        let points = contour.flatten(FLATTEN_STEPS);
        if points.len() < 2 {
            continue;
        }
        if contour.closed && point_in_polygon(&points, point) {
            return true;
        }
        for index in 0..points.len() - 1 {
            if point.distance_to_segment(points[index], points[index + 1]) <= tolerance {
                return true;
            }
        }
    }
    false
}

/// Находится ли точка внутри многоугольника (правило чётности пересечений).
pub fn point_in_polygon(points: &[Point], point: Point) -> bool {
    if points.len() < 3 {
        return false;
    }

    let mut inside = false;
    let mut previous = points[points.len() - 1];
    for current in points {
        let crosses = (current.y > point.y) != (previous.y > point.y);
        if crosses {
            let t = (point.y - current.y) / (previous.y - current.y);
            let x = current.x + t * (previous.x - current.x);
            if point.x < x {
                inside = !inside;
            }
        }
        previous = *current;
    }
    inside
}

/// Индексы элементов, по которым попадает точка.
pub fn elements_at(
    elements: &[Element],
    point: Point,
    tolerance: f32,
) -> Vec<&Element> {
    elements
        .iter()
        .filter(|element| hit_test_element(element, point, tolerance))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Element, ElementKind};
    use crate::tools::shapes::rectangle;

    fn rectangle_element() -> Element {
        Element::new(
            crate::document::ElementId(1),
            ElementKind::Shape,
            rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
        )
    }

    #[test]
    fn point_inside_filled_contour_hits() {
        let element = rectangle_element();
        assert!(hit_test_element(&element, Point::new(50.0, 50.0), 2.0));
    }

    #[test]
    fn point_far_outside_does_not_hit() {
        let element = rectangle_element();
        assert!(!hit_test_element(&element, Point::new(500.0, 500.0), 2.0));
    }

    #[test]
    fn point_near_the_edge_hits_with_tolerance() {
        let element = rectangle_element();
        assert!(hit_test_element(&element, Point::new(101.0, 50.0), 2.0));
        assert!(!hit_test_element(&element, Point::new(101.0, 50.0), 0.5));
    }

    #[test]
    fn elements_at_returns_all_hit_elements() {
        let first = rectangle_element();
        let second = Element::new(
            crate::document::ElementId(2),
            ElementKind::Shape,
            rectangle(Point::new(80.0, 80.0), Point::new(180.0, 180.0)),
        );
        let elements = vec![first, second];
        let hits = elements_at(&elements, Point::new(90.0, 90.0), 1.0);
        assert_eq!(hits.len(), 2);
    }
}
