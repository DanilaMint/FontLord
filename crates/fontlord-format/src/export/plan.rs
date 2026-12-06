//! Промежуточная модель экспорта: проект FontLord превращается в набор
//! глифов с метриками, раскладкой `cmap` и лигатурами.
//!
//! Модель используется всеми писателями (TTF/OTF/WOFF/WOFF2/EOT), чтобы
//! расчёты метрик и имён выполнялись в одном месте.

use fontlord_core::document::{Glyph, Project};
use fontlord_core::geometry::{Contour, Path, Point};
use rayon::prelude::*;

use super::curves::{self, QuadBounds, QuadContour};
use super::{BuildMode, ExportError};

/// Порог числа глифов, после которого планы глифов строятся параллельно.
///
/// Ниже порога накладные расходы rayon превышают выигрыш.
const PARALLEL_MIN_GLYPHS: usize = 64;

/// Порог числа контуров, после которого перевод в квадратичные формы
/// и проверка координат выполняются параллельно.
const PARALLEL_MIN_CONTOURS: usize = 16;

/// Боковой интервал, добавляемый к ширине глифа, если она не задана.
pub const SIDE_BEARING: f32 = 50.0;

/// Версия шрифта, записываемая в таблицу `name`.
const FONT_VERSION: &str = "Version 1.000";

/// Начертание шрифта, записываемое в таблицу `name`.
const FONT_STYLE: &str = "Regular";

/// Глиф шрифта в промежуточном представлении.
pub struct GlyphPlan {
    /// Имя глифа (для отладки и таблицы `post`).
    pub name: String,
    /// Ширина продвижения в единицах шрифта.
    pub advance: u16,
    /// Левый боковой интервал.
    pub lsb: i16,
    /// Квадратичные контуры глифа.
    pub contours: Vec<QuadContour>,
    /// Границы глифа; `None` — глиф пуст.
    pub bounds: Option<QuadBounds>,
}

impl GlyphPlan {
    /// Число точек во всех контурах глифа.
    pub fn point_count(&self) -> usize {
        self.contours.iter().map(|contour| contour.len()).sum()
    }

    /// Число контуров глифа.
    pub fn contour_count(&self) -> usize {
        self.contours.len()
    }
}

/// Лигатура в промежуточном представлении.
pub struct LigaturePlan {
    /// Идентификаторы глифов-компонентов (в порядке следования).
    pub components: Vec<u16>,
    /// Идентификатор глифа-лигатуры.
    pub ligature: u16,
}

/// Шрифт в промежуточном представлении.
pub struct FontPlan {
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    /// Имя семейства шрифта.
    pub family: String,
    /// PostScript-имя шрифта.
    pub postscript_name: String,
    /// Версия шрифта.
    pub version: String,
    /// Строка авторских прав.
    pub copyright: String,
    /// Глифы шрифта; глиф с индексом 0 — `.notdef`.
    pub glyphs: Vec<GlyphPlan>,
    /// Раскладка `cmap`: символ → идентификатор глифа.
    pub cmap: Vec<(char, u16)>,
    /// Лигатуры для таблицы `GSUB`.
    pub ligatures: Vec<LigaturePlan>,
    /// Режим параллелизации, заданный при сборке плана.
    pub mode: BuildMode,
}

impl FontPlan {
    /// Число глифов в шрифте.
    pub fn glyph_count(&self) -> u16 {
        self.glyphs.len() as u16
    }
}

/// Проверяет проект и строит промежуточную модель экспорта.
pub fn build_plan(project: &Project, mode: BuildMode) -> Result<FontPlan, ExportError> {
    if project.glyphs.is_empty() {
        return Err(ExportError::InvalidProject(
            "проект не содержит ни одного глифа".to_string(),
        ));
    }
    if project.units_per_em == 0 {
        return Err(ExportError::InvalidProject(
            "units_per_em должен быть больше нуля".to_string(),
        ));
    }

    let mut glyphs: Vec<GlyphPlan> = Vec::with_capacity(project.glyphs.len() + 2);
    // Глиф 0 — `.notdef`, обязательный для любого шрифта.
    glyphs.push(GlyphPlan {
        name: ".notdef".to_string(),
        advance: project.units_per_em / 2,
        lsb: 0,
        contours: Vec::new(),
        bounds: None,
    });

    let mut cmap: Vec<(char, u16)> = Vec::with_capacity(project.glyphs.len());
    for (index, glyph) in project.glyphs.iter().enumerate() {
        if cmap.iter().any(|(ch, _)| *ch == glyph.codepoint) {
            return Err(ExportError::InvalidProject(format!(
                "символ U+{:04X} встречается в проекте несколько раз",
                glyph.codepoint as u32
            )));
        }
        cmap.push((glyph.codepoint, (index + 1) as u16));
    }

    // Планы глифов строятся независимо друг от друга: результат сбора
    // rayon сохраняет исходный порядок глифов.
    let plans = build_glyph_plans(&project.glyphs, mode)?;
    glyphs.extend(plans);

    // Глифы лигатур идут после основных глифов.
    let mut ligatures: Vec<LigaturePlan> = Vec::new();
    for ligature in &project.ligatures {
        if ligature.components.len() < 2 {
            return Err(ExportError::InvalidProject(format!(
                "лигатура '{}' должна состоять как минимум из двух символов",
                ligature.name
            )));
        }
        let mut components = Vec::with_capacity(ligature.components.len());
        for component in &ligature.components {
            let Some((_, gid)) = cmap.iter().find(|(ch, _)| ch == component) else {
                return Err(ExportError::InvalidProject(format!(
                    "в лигатуре '{}' нет глифа для символа U+{:04X}",
                    ligature.name, *component as u32
                )));
            };
            components.push(*gid);
        }
        let gid = glyphs.len() as u16;
        let mut plan = build_glyph_plan(&ligature.glyph, None, mode)?;
        plan.name = if ligature.name.is_empty() {
            format!("liga_{}", gid)
        } else {
            sanitize_name(&ligature.name)
        };
        glyphs.push(plan);
        ligatures.push(LigaturePlan {
            components,
            ligature: gid,
        });
    }

    cmap.sort_by_key(|(ch, _)| *ch as u32);

    Ok(FontPlan {
        units_per_em: project.units_per_em,
        ascender: project.ascender,
        descender: project.descender,
        family: if project.name.is_empty() {
            "Untitled".to_string()
        } else {
            project.name.clone()
        },
        postscript_name: postscript_name(&project.name),
        version: FONT_VERSION.to_string(),
        copyright: String::new(),
        glyphs,
        cmap,
        ligatures,
        mode,
    })
}

/// Строит планы глифов проекта, при необходимости параллельно.
fn build_glyph_plans(glyphs: &[Glyph], mode: BuildMode) -> Result<Vec<GlyphPlan>, ExportError> {
    let parallel = mode == BuildMode::Parallel && glyphs.len() >= PARALLEL_MIN_GLYPHS;
    if parallel {
        glyphs
            .par_iter()
            .map(|glyph| build_glyph_plan(glyph, Some(glyph.codepoint), mode))
            .collect()
    } else {
        glyphs
            .iter()
            .map(|glyph| build_glyph_plan(glyph, Some(glyph.codepoint), mode))
            .collect()
    }
}

/// Строит план одного глифа.
fn build_glyph_plan(
    glyph: &Glyph,
    codepoint: Option<char>,
    mode: BuildMode,
) -> Result<GlyphPlan, ExportError> {
    let parallel = mode == BuildMode::Parallel;
    let mut contours: Vec<QuadContour> = Vec::new();
    let mut bounds: Option<QuadBounds> = None;
    for element in &glyph.elements {
        if !path_is_finite(&element.path, parallel) {
            return Err(ExportError::InvalidProject(format!(
                "глиф '{}' содержит нечисловые координаты",
                glyph.name
            )));
        }
        let (element_contours, element_bounds) =
            curves::convert_path_with_bounds(&element.path, parallel);
        bounds = curves::union_bounds(bounds, element_bounds);
        contours.extend(element_contours);
    }

    let advance = compute_advance(glyph, bounds);
    let lsb = bounds.map(|b| b.x_min.round() as i16).unwrap_or_default();

    Ok(GlyphPlan {
        name: if glyph.name.is_empty() {
            default_glyph_name(codepoint)
        } else {
            sanitize_name(&glyph.name)
        },
        advance,
        lsb,
        contours,
        bounds,
    })
}

/// Проверяет, что все координаты пути конечны.
///
/// Проверка идёт по аппроксимированным ломаным: так же, как это делалось
/// до появления параллельной сборки.
fn path_is_finite(path: &Path, parallel: bool) -> bool {
    let check = |contour: &Contour| {
        contour
            .flatten(64)
            .iter()
            .all(|point| point_is_finite(*point))
    };
    if parallel && path.contours.len() >= PARALLEL_MIN_CONTOURS {
        path.contours.par_iter().all(check)
    } else {
        path.contours.iter().all(check)
    }
}

/// Проверяет, что координаты точки конечны.
fn point_is_finite(point: Point) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

/// Ширина продвижения: заданная или вычисленная по границам глифа.
fn compute_advance(glyph: &Glyph, bounds: Option<QuadBounds>) -> u16 {
    if glyph.advance_width > 0 {
        return glyph.advance_width;
    }
    let width = match bounds {
        Some(bounds) => bounds.x_max + SIDE_BEARING,
        None => SIDE_BEARING * 2.0,
    };
    width.round().clamp(0.0, u16::MAX as f32) as u16
}

/// Имя глифа по умолчанию.
fn default_glyph_name(codepoint: Option<char>) -> String {
    match codepoint {
        Some(ch) => format!("uni{:04X}", ch as u32),
        None => "glyph".to_string(),
    }
}

/// Приводит имя глифа к безопасному виду (без пробелов и спецсимволов).
fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "glyph".to_string()
    } else {
        cleaned
    }
}

/// PostScript-имя шрифта: только ASCII без пробелов, не длиннее 63 символов.
fn postscript_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let cleaned = if cleaned.is_empty() {
        "Font".to_string()
    } else {
        cleaned
    };
    cleaned.chars().take(63).collect()
}

/// Имя начертания шрифта.
pub fn font_style() -> &'static str {
    FONT_STYLE
}
