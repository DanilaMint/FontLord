//! Модель документа проекта: глифы, элементы, лигатуры, настройки.

use serde::{Deserialize, Serialize};

use crate::geometry::Path;

/// Идентификатор элемента глифа.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ElementId(pub u64);

impl ElementId {
    /// Следующий свободный идентификатор.
    pub fn next(current: &mut u64) -> ElementId {
        *current += 1;
        ElementId(*current)
    }
}

/// Происхождение элемента глифа.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementKind {
    /// Нарисован кистью.
    Brush,
    /// Создан примитивом (линия, круг, прямоугольник, треугольник).
    Shape,
    /// Импортирован из готового шрифта.
    Imported,
}

/// Элемент глифа — нарисованная фигура.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: ElementId,
    pub kind: ElementKind,
    pub path: Path,
}

impl Element {
    pub fn new(id: ElementId, kind: ElementKind, path: Path) -> Self {
        Self { id, kind, path }
    }
}

/// Глиф шрифта.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph {
    /// Символ, которому соответствует глиф.
    pub codepoint: char,
    /// Имя глифа (для отладочных и post-таблиц).
    pub name: String,
    /// Ширина продвижения в единицах шрифта.
    pub advance_width: u16,
    pub elements: Vec<Element>,
}

impl Glyph {
    pub fn new(codepoint: char) -> Self {
        Self {
            codepoint,
            name: default_glyph_name(codepoint),
            advance_width: 0,
            elements: Vec::new(),
        }
    }
}

/// Лигатура — последовательность символов, отрисованная одним глифом.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ligature {
    pub name: String,
    /// Символы, из которых собирается лигатура.
    pub components: Vec<char>,
    pub glyph: Glyph,
}

/// Вариант темы оформления.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    Dark,
    Light,
    System,
}

/// Язык интерфейса.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    English,
    Russian,
}

impl Language {
    /// Код языка по BCP 47 (для Fluent).
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Russian => "ru",
        }
    }
}

/// Настройки проекта.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub theme: ThemeKind,
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeKind::System,
            language: Language::English,
        }
    }
}

/// Проект шрифта.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    /// Единиц шрифта на дюйм (обычно 1000).
    pub units_per_em: u16,
    /// Высота верхнего выносного элемента.
    pub ascender: i16,
    /// Глубина нижнего выносного элемента (обычно отрицательная).
    pub descender: i16,
    pub glyphs: Vec<Glyph>,
    pub ligatures: Vec<Ligature>,
    pub settings: Settings,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "Untitled".to_string(),
            units_per_em: 1000,
            ascender: 800,
            descender: -200,
            glyphs: Vec::new(),
            ligatures: Vec::new(),
            settings: Settings::default(),
        }
    }
}

impl Project {
    /// Находит глиф по символу.
    pub fn glyph(&self, codepoint: char) -> Option<&Glyph> {
        self.glyphs.iter().find(|g| g.codepoint == codepoint)
    }

    /// Находит глиф по символу или создаёт новый пустой.
    pub fn glyph_mut_or_create(&mut self, codepoint: char) -> &mut Glyph {
        if let Some(index) = self.glyphs.iter().position(|g| g.codepoint == codepoint) {
            return &mut self.glyphs[index];
        }
        self.glyphs.push(Glyph::new(codepoint));
        self.glyphs.last_mut().expect("глиф только что добавлен")
    }
}

/// Имя глифа по умолчанию: `uniXXXX` для непечатных символов.
fn default_glyph_name(codepoint: char) -> String {
    match codepoint {
        'a'..='z' | 'A'..='Z' | '0'..='9' => format!("glyph_{codepoint}"),
        _ => format!("uni{:04X}", codepoint as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_mut_or_create_creates_once() {
        let mut project = Project::default();
        project.glyph_mut_or_create('A');
        project.glyph_mut_or_create('A');
        assert_eq!(project.glyphs.len(), 1);
    }

    #[test]
    fn default_project_metrics_are_sane() {
        let project = Project::default();
        assert_eq!(project.units_per_em, 1000);
        assert!(project.ascender > 0);
        assert!(project.descender < 0);
    }
}
