//! Выделение элементов глифа и операции над выделением.
//!
//! Операции работают с глифом напрямую; запись в историю (undo/redo)
//! делает вызывающий код, сохраняя снимок состояния до изменения.

use rayon::prelude::*;

use crate::document::{Element, ElementId, Glyph};
use crate::geometry::{Bounds, Point};

/// Порог числа элементов глифа, начиная с которого границы считаются параллельно.
const PARALLEL_MIN_ELEMENTS: usize = 256;

/// Набор выделенных элементов глифа.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    ids: Vec<ElementId>,
}

impl Selection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Идентификаторы выделенных элементов.
    pub fn ids(&self) -> &[ElementId] {
        &self.ids
    }

    /// Содержит ли элемент выделение.
    pub fn contains(&self, id: ElementId) -> bool {
        self.ids.contains(&id)
    }

    /// Заменяет выделение одним элементом.
    pub fn select_only(&mut self, id: ElementId) {
        self.ids.clear();
        self.ids.push(id);
    }

    /// Добавляет элемент в выделение, если его ещё нет.
    pub fn add(&mut self, id: ElementId) {
        if !self.contains(id) {
            self.ids.push(id);
        }
    }

    /// Переключает состояние элемента в выделении.
    pub fn toggle(&mut self, id: ElementId) {
        if let Some(position) = self.ids.iter().position(|current| *current == id) {
            self.ids.remove(position);
        } else {
            self.ids.push(id);
        }
    }

    /// Снимает выделение.
    pub fn clear(&mut self) {
        self.ids.clear();
    }
}

/// Выделяет все элементы глифа.
pub fn select_all(glyph: &Glyph) -> Selection {
    Selection {
        ids: glyph.elements.iter().map(|element| element.id).collect(),
    }
}

/// Сдвигает выделенные элементы на указанный вектор.
pub fn move_elements(glyph: &mut Glyph, ids: &[ElementId], delta: Point) {
    for element in &mut glyph.elements {
        if ids.contains(&element.id) {
            element.path.translate(delta);
        }
    }
}

/// Элементы глифа, чьи границы пересекаются с прямоугольником.
///
/// Работает как «резиновая» рамка: выделяются все элементы, которые хоть
/// чуть касаются прямоугольника, поэтому простое касание границ тоже
/// считается пересечением.
pub fn select_in_rect(glyph: &Glyph, rect: Bounds) -> Vec<ElementId> {
    glyph
        .elements
        .iter()
        .filter(|element| {
            element
                .path
                .bounds()
                .is_some_and(|bounds| bounds.overlaps_touching(&rect))
        })
        .map(|element| element.id)
        .collect()
}

/// Масштабирует выделенные элементы относительно точки `center`.
///
/// `factor` должен быть больше нуля.
pub fn scale_elements(glyph: &mut Glyph, ids: &[ElementId], center: Point, factor: f32) {
    for element in &mut glyph.elements {
        if ids.contains(&element.id) {
            element.path.scale_about(center, factor);
        }
    }
}

/// Поворачивает выделенные элементы вокруг точки `center` на угол `angle_rad`.
///
/// Положительный угол — поворот против часовой стрелки.
pub fn rotate_elements(glyph: &mut Glyph, ids: &[ElementId], center: Point, angle_rad: f32) {
    for element in &mut glyph.elements {
        if ids.contains(&element.id) {
            element.path.rotate_about(center, angle_rad);
        }
    }
}

/// Удаляет выделенные элементы; возвращает количество удалённых.
pub fn delete_elements(glyph: &mut Glyph, ids: &[ElementId]) -> usize {
    let before = glyph.elements.len();
    glyph.elements.retain(|element| !ids.contains(&element.id));
    before - glyph.elements.len()
}

/// Копирует выделенные элементы (глубокое копирование путей).
pub fn copy_elements(glyph: &Glyph, ids: &[ElementId]) -> Vec<Element> {
    glyph
        .elements
        .iter()
        .filter(|element| ids.contains(&element.id))
        .cloned()
        .collect()
}

/// Вставляет скопированные элементы со сдвигом и возвращает их новые идентификаторы.
pub fn paste_elements(
    glyph: &mut Glyph,
    elements: Vec<Element>,
    offset: Point,
    next_id: &mut u64,
) -> Vec<ElementId> {
    let mut inserted = Vec::with_capacity(elements.len());
    for mut element in elements {
        let id = ElementId::next(next_id);
        element.id = id;
        element.path.translate(offset);
        glyph.elements.push(element);
        inserted.push(id);
    }
    inserted
}

/// Общие границы выделенных элементов.
///
/// Границы элементов считаются параллельно при большом числе элементов;
/// результат совпадает с последовательным вариантом
/// [`selection_bounds_sequential`].
pub fn selection_bounds(glyph: &Glyph, ids: &[ElementId]) -> Option<Bounds> {
    let per_element: Vec<Option<Bounds>> = if glyph.elements.len() < PARALLEL_MIN_ELEMENTS {
        glyph
            .elements
            .iter()
            .map(|element| selected_bounds(element, ids))
            .collect()
    } else {
        glyph
            .elements
            .par_iter()
            .map(|element| selected_bounds(element, ids))
            .collect()
    };
    merge_element_bounds(per_element)
}

/// Последовательный вариант [`selection_bounds`] — эталон для тестов.
pub fn selection_bounds_sequential(glyph: &Glyph, ids: &[ElementId]) -> Option<Bounds> {
    let per_element: Vec<Option<Bounds>> = glyph
        .elements
        .iter()
        .map(|element| selected_bounds(element, ids))
        .collect();
    merge_element_bounds(per_element)
}

/// Границы элемента, если он входит в выделение.
fn selected_bounds(element: &Element, ids: &[ElementId]) -> Option<Bounds> {
    if !ids.contains(&element.id) {
        return None;
    }
    element.path.bounds()
}

/// Объединение границ элементов в порядке элементов глифа.
fn merge_element_bounds(per_element: Vec<Option<Bounds>>) -> Option<Bounds> {
    let mut result: Option<Bounds> = None;
    for bounds in per_element.into_iter().flatten() {
        result = Some(match result {
            Some(current) => Bounds {
                min: Point::new(
                    current.min.x.min(bounds.min.x),
                    current.min.y.min(bounds.min.y),
                ),
                max: Point::new(
                    current.max.x.max(bounds.max.x),
                    current.max.y.max(bounds.max.y),
                ),
            },
            None => bounds,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::ElementKind;
    use crate::geometry::Path;
    use crate::tools::shapes::rectangle;

    fn glyph_with_two_elements() -> Glyph {
        let mut glyph = Glyph::new('A');
        glyph.elements.push(Element::new(
            ElementId(1),
            ElementKind::Shape,
            rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0)),
        ));
        glyph.elements.push(Element::new(
            ElementId(2),
            ElementKind::Shape,
            rectangle(Point::new(200.0, 0.0), Point::new(300.0, 100.0)),
        ));
        glyph
    }

    #[test]
    fn selection_toggles_elements() {
        let mut selection = Selection::new();
        selection.toggle(ElementId(1));
        assert!(selection.contains(ElementId(1)));
        assert_eq!(selection.len(), 1);
        selection.toggle(ElementId(1));
        assert!(selection.is_empty());
    }

    #[test]
    fn move_elements_shifts_only_selected_ones() {
        let mut glyph = glyph_with_two_elements();
        move_elements(&mut glyph, &[ElementId(1)], Point::new(10.0, 20.0));
        let first = glyph.elements[0].path.bounds().expect("bounds");
        let second = glyph.elements[1].path.bounds().expect("bounds");
        assert_eq!(first.min, Point::new(10.0, 20.0));
        assert_eq!(second.min, Point::new(200.0, 0.0));
    }

    #[test]
    fn delete_elements_removes_selected_ones() {
        let mut glyph = glyph_with_two_elements();
        let removed = delete_elements(&mut glyph, &[ElementId(1)]);
        assert_eq!(removed, 1);
        assert_eq!(glyph.elements.len(), 1);
    }

    #[test]
    fn paste_creates_new_ids_and_offset() {
        let mut glyph = glyph_with_two_elements();
        let copied = copy_elements(&glyph, &[ElementId(1)]);
        let mut next_id = 2;
        let inserted = paste_elements(&mut glyph, copied, Point::new(5.0, 5.0), &mut next_id);
        assert_eq!(inserted, vec![ElementId(3)]);
        assert_eq!(glyph.elements.len(), 3);
        let pasted = glyph.elements[2].path.bounds().expect("bounds");
        assert_eq!(pasted.min, Point::new(5.0, 5.0));
    }

    #[test]
    fn selection_bounds_cover_all_selected_elements() {
        let glyph = glyph_with_two_elements();
        let bounds = selection_bounds(&glyph, &[ElementId(1), ElementId(2)]).expect("bounds");
        assert_eq!(bounds.min, Point::new(0.0, 0.0));
        assert_eq!(bounds.max, Point::new(300.0, 100.0));
    }

    #[test]
    fn select_all_covers_every_element() {
        let glyph = glyph_with_two_elements();
        assert_eq!(select_all(&glyph).len(), 2);
    }

    #[test]
    fn empty_path_element_has_no_bounds() {
        let glyph = Glyph {
            codepoint: 'B',
            name: "B".into(),
            advance_width: 0,
            elements: vec![Element::new(ElementId(1), ElementKind::Brush, Path::new())],
        };
        assert!(selection_bounds(&glyph, &[ElementId(1)]).is_none());
    }

    /// Глиф с большим числом элементов — заведомо больше порога параллелизации.
    fn glyph_with_many_elements(count: usize) -> Glyph {
        let mut glyph = Glyph::new('C');
        for index in 0..count {
            let x = (index % 10) as f32 * 20.0;
            let y = (index / 10) as f32 * 20.0;
            glyph.elements.push(Element::new(
                ElementId(index as u64 + 1),
                ElementKind::Shape,
                rectangle(Point::new(x, y), Point::new(x + 10.0, y + 10.0)),
            ));
        }
        glyph
    }

    #[test]
    fn select_in_rect_picks_touching_and_overlapping_elements() {
        let glyph = glyph_with_two_elements();
        // Прямоугольник касается первого элемента и перекрывает второй.
        let rect = Bounds {
            min: Point::new(100.0, 0.0),
            max: Point::new(250.0, 100.0),
        };
        let ids = select_in_rect(&glyph, rect);
        assert_eq!(ids, vec![ElementId(1), ElementId(2)]);
    }

    #[test]
    fn select_in_rect_skips_elements_outside() {
        let glyph = glyph_with_two_elements();
        let rect = Bounds {
            min: Point::new(400.0, 400.0),
            max: Point::new(500.0, 500.0),
        };
        assert!(select_in_rect(&glyph, rect).is_empty());
    }

    #[test]
    fn scale_elements_scales_only_selected_ones() {
        let mut glyph = glyph_with_two_elements();
        scale_elements(&mut glyph, &[ElementId(1)], Point::new(0.0, 0.0), 2.0);
        let first = glyph.elements[0].path.bounds().expect("bounds");
        let second = glyph.elements[1].path.bounds().expect("bounds");
        assert_eq!(first.min, Point::new(0.0, 0.0));
        assert_eq!(first.max, Point::new(200.0, 200.0));
        assert_eq!(second.min, Point::new(200.0, 0.0));
    }

    #[test]
    fn scale_elements_keeps_center_fixed() {
        let mut glyph = glyph_with_two_elements();
        scale_elements(&mut glyph, &[ElementId(1)], Point::new(50.0, 50.0), 3.0);
        let first = glyph.elements[0].path.bounds().expect("bounds");
        // Точка центра (50, 50) остаётся на месте, остальные отходят от неё.
        assert_eq!(first.min, Point::new(-100.0, -100.0));
        assert_eq!(first.max, Point::new(200.0, 200.0));
    }

    #[test]
    fn rotate_elements_rotates_only_selected_ones() {
        let mut glyph = glyph_with_two_elements();
        rotate_elements(
            &mut glyph,
            &[ElementId(1)],
            Point::new(0.0, 0.0),
            std::f32::consts::FRAC_PI_2,
        );
        let first = glyph.elements[0].path.bounds().expect("bounds");
        let second = glyph.elements[1].path.bounds().expect("bounds");
        // Прямоугольник (0..100, 0..100) после поворота стал (0..-100, 0..100).
        assert!((first.min.x + 100.0).abs() < 1e-4);
        assert!((first.max.x).abs() < 1e-4);
        assert!((first.min.y).abs() < 1e-4);
        assert!((first.max.y - 100.0).abs() < 1e-4);
        assert_eq!(second.min, Point::new(200.0, 0.0));
    }

    #[test]
    fn parallel_selection_bounds_match_sequential_bit_for_bit() {
        let glyph = glyph_with_many_elements(300);
        let ids: Vec<ElementId> = (0..300).map(|index| ElementId(index + 1)).collect();
        let parallel = selection_bounds(&glyph, &ids).expect("границы вычисляются");
        let sequential = selection_bounds_sequential(&glyph, &ids).expect("границы вычисляются");
        assert_eq!(parallel.min.x.to_bits(), sequential.min.x.to_bits());
        assert_eq!(parallel.min.y.to_bits(), sequential.min.y.to_bits());
        assert_eq!(parallel.max.x.to_bits(), sequential.max.x.to_bits());
        assert_eq!(parallel.max.y.to_bits(), sequential.max.y.to_bits());
    }
}
