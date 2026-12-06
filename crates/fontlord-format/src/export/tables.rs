//! Построение таблиц шрифта TrueType: `head`, `hhea`, `hmtx`, `maxp`,
//! `cmap`, `name`, `OS/2`, `post`, `glyf`/`loca`.

use rayon::prelude::*;
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{Bbox, Contour, Glyf, GlyfLocaBuilder, SimpleGlyph};
use write_fonts::tables::head::{Flags, Head, MacStyle};
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::{Hmtx, LongMetric};
use write_fonts::tables::loca::Loca;
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::Os2;
use write_fonts::tables::post::Post;
use write_fonts::types::{FWord, Fixed, GlyphId, LongDateTime, NameId, Tag, UfWord};

use super::curves::QuadBounds;
use super::plan::{FontPlan, GlyphPlan};
use super::{BuildMode, ExportError};

/// Порог числа глифов, после которого их сборка идёт параллельно.
const PARALLEL_MIN_GLYPHS: usize = 64;

/// Таблицы `glyf` и `loca` вместе с форматом `loca`.
pub struct GlyfTables {
    pub glyf: Glyf,
    pub loca: Loca,
    /// 0 — короткий формат `loca`, 1 — длинный.
    pub loca_format: i16,
}

/// Таблица `head`.
pub fn build_head(plan: &FontPlan, loca_format: i16) -> Head {
    let (x_min, y_min, x_max, y_max) = global_bounds(plan);
    Head::new(
        Fixed::from_f64(1.0),
        0,
        Flags::empty(),
        plan.units_per_em,
        LongDateTime::new(0),
        LongDateTime::new(0),
        x_min,
        y_min,
        x_max,
        y_max,
        MacStyle::empty(),
        8,
        loca_format,
    )
}

/// Таблица `hhea`.
pub fn build_hhea(plan: &FontPlan) -> Hhea {
    let (x_min, _, x_max, _) = global_bounds(plan);
    let mut min_lsb = 0i16;
    let mut max_advance = 0u16;
    for glyph in &plan.glyphs {
        min_lsb = min_lsb.min(glyph.lsb);
        max_advance = max_advance.max(glyph.advance);
    }
    Hhea::new(
        FWord::from(plan.ascender),
        FWord::from(plan.descender),
        FWord::from(0),
        UfWord::from(max_advance),
        FWord::from(min_lsb),
        FWord::from(0),
        FWord::from((i32::from(x_max) - i32::from(x_min)) as i16),
        0,
        0,
        0,
        plan.glyph_count(),
    )
}

/// Таблица `hmtx`: у каждого глифа своя горизонтальная метрика.
pub fn build_hmtx(plan: &FontPlan) -> Hmtx {
    let metrics = plan
        .glyphs
        .iter()
        .map(|glyph| LongMetric::new(glyph.advance, glyph.lsb))
        .collect();
    Hmtx::new(metrics, Vec::new())
}

/// Таблица `maxp`.
pub fn build_maxp(plan: &FontPlan) -> Maxp {
    let mut max_points = 0u16;
    let mut max_contours = 0u16;
    for glyph in &plan.glyphs {
        max_points = max_points.max(glyph.point_count() as u16);
        max_contours = max_contours.max(glyph.contour_count() as u16);
    }
    Maxp {
        num_glyphs: plan.glyph_count(),
        max_points: Some(max_points),
        max_contours: Some(max_contours),
        max_composite_points: Some(0),
        max_composite_contours: Some(0),
        max_zones: Some(2),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(0),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(0),
        max_component_depth: Some(0),
    }
}

/// Таблица `cmap`: раскладка «символ → глиф».
pub fn build_cmap(plan: &FontPlan) -> Result<Cmap, ExportError> {
    let mappings = plan
        .cmap
        .iter()
        .map(|(ch, gid)| (*ch, GlyphId::new(*gid as u32)));
    Cmap::from_mappings(mappings).map_err(|error| ExportError::Font(error.to_string()))
}

/// Таблица `name` с именами шрифта.
pub fn build_name(plan: &FontPlan) -> Name {
    let full_name = format!("{} {}", plan.family, super::plan::font_style());
    let unique_id = format!("{};{}", plan.postscript_name, plan.version);
    let entries: Vec<(NameId, &str)> = vec![
        (NameId::COPYRIGHT_NOTICE, plan.copyright.as_str()),
        (NameId::FAMILY_NAME, plan.family.as_str()),
        (NameId::SUBFAMILY_NAME, super::plan::font_style()),
        (NameId::UNIQUE_ID, unique_id.as_str()),
        (NameId::FULL_NAME, full_name.as_str()),
        (NameId::VERSION_STRING, plan.version.as_str()),
        (NameId::POSTSCRIPT_NAME, plan.postscript_name.as_str()),
    ];

    let mut records: Vec<NameRecord> = entries
        .into_iter()
        .map(|(name_id, value)| {
            NameRecord::new(
                3,      // Windows
                1,      // Unicode BMP
                0x0409, // английский
                name_id,
                value.to_string().into(),
            )
        })
        .collect();
    records.sort();

    Name::new(records)
}

/// Таблица `OS/2` (версия 4).
pub fn build_os2(plan: &FontPlan) -> Os2 {
    let (_x_min, y_min, _x_max, y_max) = global_bounds(plan);
    let advance_sum: u32 = plan
        .glyphs
        .iter()
        .map(|glyph| u32::from(glyph.advance))
        .sum();
    let average_width = if plan.glyphs.is_empty() {
        0
    } else {
        (advance_sum / plan.glyphs.len() as u32) as i16
    };
    let first_char = plan.cmap.first().map(|(ch, _)| *ch as u32).unwrap_or(0);
    let last_char = plan.cmap.last().map(|(ch, _)| *ch as u32).unwrap_or(0);

    let vertical = vertical_metrics(plan);
    Os2 {
        x_avg_char_width: average_width,
        us_weight_class: 400,
        us_width_class: 5,
        fs_type: 0,
        y_subscript_x_size: vertical.subscript_x_size,
        y_subscript_y_size: vertical.subscript_y_size,
        y_subscript_x_offset: 0,
        y_subscript_y_offset: vertical.subscript_y_offset,
        y_superscript_x_size: vertical.superscript_x_size,
        y_superscript_y_size: vertical.superscript_y_size,
        y_superscript_x_offset: 0,
        y_superscript_y_offset: vertical.superscript_y_offset,
        y_strikeout_size: vertical.strikeout_size,
        y_strikeout_position: vertical.strikeout_position,
        s_family_class: 0,
        panose_10: [2, 0, 5, 0, 0, 0, 0, 0, 0, 0],
        ul_unicode_range_1: unicode_range_bit(plan, 0),
        ul_unicode_range_2: unicode_range_bit(plan, 1),
        ul_unicode_range_3: unicode_range_bit(plan, 2),
        ul_unicode_range_4: unicode_range_bit(plan, 3),
        ach_vend_id: Tag::new(b"FLRD"),
        fs_selection: write_fonts::tables::os2::SelectionFlags::REGULAR,
        us_first_char_index: first_char.min(u32::from(u16::MAX)) as u16,
        us_last_char_index: last_char.min(u32::from(u16::MAX)) as u16,
        s_typo_ascender: plan.ascender,
        s_typo_descender: plan.descender,
        s_typo_line_gap: 0,
        us_win_ascent: plan.ascender.max(0) as u16,
        us_win_descent: plan.descender.unsigned_abs(),
        ul_code_page_range_1: Some(0),
        ul_code_page_range_2: Some(0),
        sx_height: Some(y_max.min(y_min + plan.units_per_em as i16 / 2)),
        s_cap_height: Some(y_max),
        us_default_char: Some(0),
        us_break_char: Some(0),
        us_max_context: Some(1),
        us_lower_optical_point_size: None,
        us_upper_optical_point_size: None,
    }
}

/// Вертикальные метрики шрифта (надстрочные, подстрочные, зачёркивание).
struct VerticalMetrics {
    subscript_x_size: i16,
    subscript_y_size: i16,
    subscript_y_offset: i16,
    superscript_x_size: i16,
    superscript_y_size: i16,
    superscript_y_offset: i16,
    strikeout_size: i16,
    strikeout_position: i16,
}

/// Рассчитывает вертикальные метрики по размеру шрифта.
fn vertical_metrics(plan: &FontPlan) -> VerticalMetrics {
    let units = i32::from(plan.units_per_em);
    VerticalMetrics {
        subscript_x_size: (units * 65 / 100) as i16,
        subscript_y_size: (units * 60 / 100) as i16,
        subscript_y_offset: (units * 75 / 1000) as i16,
        superscript_x_size: (units * 65 / 100) as i16,
        superscript_y_size: (units * 60 / 100) as i16,
        superscript_y_offset: (units * 35 / 1000) as i16,
        strikeout_size: (units / 10) as i16,
        strikeout_position: (i32::from(plan.ascender) / 2) as i16,
    }
}

/// Таблица `post` версии 2.0 с именами глифов.
///
/// Имена берутся из модели проекта (`Glyph::name`): стандартные имена
/// Macintosh используются как есть, остальные записываются в область
/// пользовательских строк таблицы.
pub fn build_post(plan: &FontPlan) -> Post {
    let names: Vec<&str> = plan
        .glyphs
        .iter()
        .map(|glyph| glyph.name.as_str())
        .collect();
    let mut post = Post::new_v2(names);
    post.italic_angle = Fixed::from_f64(0.0);
    post.underline_position = FWord::from(-(plan.units_per_em as i16 / 10));
    post.underline_thickness = FWord::from((plan.units_per_em as i16 / 10).max(1));
    post
}

/// Таблицы `glyf` и `loca`.
pub fn build_glyf(plan: &FontPlan) -> Result<GlyfTables, ExportError> {
    // Глифы собираются независимо друг от друга; сборщик `glyf` требует
    // строгого порядка, поэтому в него глифы добавляются последовательно.
    let simple_glyphs = build_simple_glyphs(plan);
    let mut builder = GlyfLocaBuilder::new();
    for (index, simple) in simple_glyphs.iter().enumerate() {
        builder
            .add_glyph(simple)
            .map_err(|error| ExportError::Font(format!("глиф №{}: {}", index, error)))?;
    }
    let (glyf, loca, format) = builder.build();
    Ok(GlyfTables {
        glyf,
        loca,
        loca_format: match format {
            write_fonts::tables::loca::LocaFormat::Short => 0,
            write_fonts::tables::loca::LocaFormat::Long => 1,
        },
    })
}

/// Строит простые глифы шрифта, при необходимости параллельно.
fn build_simple_glyphs(plan: &FontPlan) -> Vec<SimpleGlyph> {
    let parallel = plan.mode == BuildMode::Parallel && plan.glyphs.len() >= PARALLEL_MIN_GLYPHS;
    if parallel {
        plan.glyphs.par_iter().map(build_simple_glyph).collect()
    } else {
        plan.glyphs.iter().map(build_simple_glyph).collect()
    }
}

/// Простой глиф из квадратичных контуров.
fn build_simple_glyph(glyph: &GlyphPlan) -> SimpleGlyph {
    let contours = glyph
        .contours
        .iter()
        .map(|contour| {
            let points: Vec<read_fonts::tables::glyf::CurvePoint> = contour
                .iter()
                .map(|point| {
                    read_fonts::tables::glyf::CurvePoint::new(
                        clamp_i16(point.point.x),
                        clamp_i16(point.point.y),
                        point.on_curve,
                    )
                })
                .collect();
            Contour::from(points)
        })
        .collect();

    let bbox = match glyph.bounds {
        Some(bounds) => bbox_from(bounds),
        None => Bbox::default(),
    };

    SimpleGlyph {
        bbox,
        contours,
        instructions: Vec::new(),
        overlaps: false,
    }
}

/// Границы глифа в виде `Bbox`.
fn bbox_from(bounds: QuadBounds) -> Bbox {
    Bbox {
        x_min: clamp_i16(bounds.x_min),
        y_min: clamp_i16(bounds.y_min),
        x_max: clamp_i16(bounds.x_max),
        y_max: clamp_i16(bounds.y_max),
    }
}

/// Округление координаты до `i16` с ограничением диапазона.
fn clamp_i16(value: f32) -> i16 {
    value
        .round()
        .clamp(i32::from(i16::MIN) as f32, i32::from(i16::MAX) as f32) as i16
}

/// Общие границы шрифта.
fn global_bounds(plan: &FontPlan) -> (i16, i16, i16, i16) {
    let mut result: Option<(i16, i16, i16, i16)> = None;
    for glyph in &plan.glyphs {
        let Some(bounds) = glyph.bounds else {
            continue;
        };
        let current = (
            clamp_i16(bounds.x_min),
            clamp_i16(bounds.y_min),
            clamp_i16(bounds.x_max),
            clamp_i16(bounds.y_max),
        );
        result = Some(match result {
            Some((x_min, y_min, x_max, y_max)) => (
                x_min.min(current.0),
                y_min.min(current.1),
                x_max.max(current.2),
                y_max.max(current.3),
            ),
            None => current,
        });
    }
    result.unwrap_or((0, 0, 0, 0))
}

/// Бит диапазона Unicode для базовой латиницы.
///
/// Диапазоны `OS/2` задаются битами; для символов ASCII выставляется бит 0
/// первого диапазона (`Basic Latin`).
fn unicode_range_bit(plan: &FontPlan, index: usize) -> u32 {
    let has_ascii = plan.cmap.iter().any(|(ch, _)| (*ch as u32) < 0x80);
    match (index, has_ascii) {
        (0, true) => 1,
        _ => 0,
    }
}
