//! Рекомендуемые метрики шрифта: высоты строчных и прописных букв.
//!
//! Метрики нужны, чтобы на холсте можно было показать направляющие линии:
//! базовую линию, рекомендуемую высоту строчных и прописных букв, а также
//! границы выносных элементов.

/// Доля высоты строчных букв от высоты шрифта.
pub const X_HEIGHT_RATIO: f32 = 0.5;

/// Доля высоты прописных букв от высоты шрифта.
pub const CAP_HEIGHT_RATIO: f32 = 0.7;

/// Вид направляющей линии.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuidelineKind {
    /// Базовая линия — опора букв.
    Baseline,
    /// Рекомендуемая высота строчных букв.
    XHeight,
    /// Рекомендуемая высота прописных букв.
    CapHeight,
    /// Верхняя граница выносного элемента.
    Ascender,
    /// Нижняя граница выносного элемента.
    Descender,
}

/// Направляющая линия: вид и положение по вертикали в единицах шрифта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guideline {
    /// Вид линии.
    pub kind: GuidelineKind,
    /// Положение линии по вертикали в единицах шрифта.
    pub y: f32,
}

/// Рекомендуемые метрики шрифта в единицах шрифта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontMetrics {
    /// Единиц шрифта на эм.
    pub units_per_em: u16,
    /// Высота верхнего выносного элемента.
    pub ascender: i16,
    /// Глубина нижнего выносного элемента (обычно отрицательная).
    pub descender: i16,
    /// Рекомендуемая высота строчных букв.
    pub x_height: i16,
    /// Рекомендуемая высота прописных букв.
    pub cap_height: i16,
}

impl FontMetrics {
    /// Рекомендуемые метрики для шрифта с заданными параметрами.
    ///
    /// Высота выносных элементов берётся из проекта, а высоты строчных и
    /// прописных букв — от типичных долей эма.
    pub fn recommended(units_per_em: u16, ascender: i16, descender: i16) -> Self {
        let units_per_em = units_per_em.max(1);
        Self {
            units_per_em,
            ascender,
            descender,
            x_height: (units_per_em as f32 * X_HEIGHT_RATIO).round() as i16,
            cap_height: (units_per_em as f32 * CAP_HEIGHT_RATIO).round() as i16,
        }
    }

    /// Направляющие линии снизу вверх.
    pub fn guidelines(&self) -> Vec<Guideline> {
        vec![
            Guideline {
                kind: GuidelineKind::Descender,
                y: f32::from(self.descender),
            },
            Guideline {
                kind: GuidelineKind::Baseline,
                y: 0.0,
            },
            Guideline {
                kind: GuidelineKind::XHeight,
                y: f32::from(self.x_height),
            },
            Guideline {
                kind: GuidelineKind::CapHeight,
                y: f32::from(self.cap_height),
            },
            Guideline {
                kind: GuidelineKind::Ascender,
                y: f32::from(self.ascender),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_metrics_use_typical_ratios() {
        let metrics = FontMetrics::recommended(1000, 800, -200);
        assert_eq!(metrics.x_height, 500);
        assert_eq!(metrics.cap_height, 700);
        assert_eq!(metrics.ascender, 800);
        assert_eq!(metrics.descender, -200);
    }

    #[test]
    fn metrics_scale_with_units_per_em() {
        let metrics = FontMetrics::recommended(2048, 1638, -410);
        assert_eq!(metrics.x_height, 1024);
        assert_eq!(metrics.cap_height, 1434);
    }

    #[test]
    fn guidelines_are_ordered_from_bottom_to_top() {
        let metrics = FontMetrics::recommended(1000, 800, -200);
        let guidelines = metrics.guidelines();
        assert_eq!(guidelines.len(), 5);
        let kinds: Vec<GuidelineKind> = guidelines.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds,
            vec![
                GuidelineKind::Descender,
                GuidelineKind::Baseline,
                GuidelineKind::XHeight,
                GuidelineKind::CapHeight,
                GuidelineKind::Ascender,
            ]
        );
        for pair in guidelines.windows(2) {
            assert!(pair[0].y < pair[1].y, "линии идут снизу вверх");
        }
    }

    #[test]
    fn zero_units_per_em_does_not_break_metrics() {
        let metrics = FontMetrics::recommended(0, 800, -200);
        assert!(metrics.x_height >= 0);
        assert!(metrics.cap_height >= metrics.x_height);
    }
}
