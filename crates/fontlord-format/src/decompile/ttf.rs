//! Импорт sfnt-шрифта (TTF/OTF) в модель проекта.

use std::collections::BTreeMap;
use std::sync::Arc;

use fontlord_core::document::{Element, ElementId, ElementKind, Glyph, Project};
use fontlord_core::geometry::Contour;
use rayon::prelude::*;
use read_fonts::model::Font;
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::model::{Blob, Source, TableFunction};
use read_fonts::types::{GlyphId, NameId, Tag};

use super::outline::OutlineBuilder;
use super::{DecompileError, ImportMode};

/// Порог числа глифов, после которого контуры извлекаются параллельно.
const PARALLEL_MIN_GLYPHS: usize = 32;

/// Таблицы шрифта: тег → содержимое.
pub(crate) type TableMap = BTreeMap<Tag, Vec<u8>>;

/// Импортирует sfnt-файл (TTF или OTF) в проект.
pub(crate) fn import_sfnt(bytes: &[u8], mode: ImportMode) -> Result<Project, DecompileError> {
    if bytes.len() < 12 {
        return Err(DecompileError::invalid_font("файл слишком короткий"));
    }
    let source = Source::Blob(Blob::Shared(Arc::new(bytes.to_vec())));
    let Some(font) = Font::new(source, 0) else {
        return Err(DecompileError::invalid_font(
            "не удалось прочитать таблицы sfnt",
        ));
    };
    import_font(&font, mode)
}

/// Импортирует шрифт, собранный из отдельных таблиц (WOFF/WOFF2).
pub(crate) fn import_tables(
    tables: &TableMap,
    mode: ImportMode,
) -> Result<Project, DecompileError> {
    let map = tables.clone();
    let table_fn = TableFunction::new(Arc::new(move |tag: Tag| {
        map.get(&tag)
            .map(|data| Blob::Shared(Arc::new(data.clone())))
    }));
    let Some(font) = Font::new(Source::TableFunction(table_fn), 0) else {
        return Err(DecompileError::invalid_font(
            "не удалось прочитать таблицы шрифта",
        ));
    };
    import_font(&font, mode)
}

/// Переносит глифы шрифта в проект.
fn import_font(font: &Font, mode: ImportMode) -> Result<Project, DecompileError> {
    let mut project = Project {
        name: family_name(font),
        units_per_em: font.units_per_em(),
        ..Project::default()
    };
    if let Some(line) = font.metrics().hhea_line {
        project.ascender = line.ascender.to_f32().round() as i16;
        project.descender = line.descender.to_f32().round() as i16;
    }

    // Контуры глифов извлекаются независимо друг от друга; сбор результата
    // сохраняет порядок символов, поэтому проект получается одинаковым
    // при последовательном и параллельном импорте.
    let prepared = prepare_glyphs(font, mode);
    let mut next_id = 0u64;
    for prepared in prepared {
        let mut glyph = Glyph::new(prepared.codepoint);
        glyph.name = prepared.name;
        glyph.advance_width = prepared.advance_width;
        for contour in prepared.contours {
            let path = fontlord_core::geometry::Path {
                contours: vec![contour],
            };
            if path.is_empty() {
                continue;
            }
            let id = ElementId::next(&mut next_id);
            glyph
                .elements
                .push(Element::new(id, ElementKind::Imported, path));
        }
        project.glyphs.push(glyph);
    }
    if project.glyphs.is_empty() {
        return Err(DecompileError::invalid_font(
            "в шрифте нет ни одного символа в cmap",
        ));
    }
    Ok(project)
}

/// Глиф, подготовленный к переносу в проект.
struct PreparedGlyph {
    codepoint: char,
    name: String,
    advance_width: u16,
    contours: Vec<Contour>,
}

/// Извлекает контуры всех глифов шрифта, при необходимости параллельно.
fn prepare_glyphs(font: &Font, mode: ImportMode) -> Vec<PreparedGlyph> {
    let pairs: Vec<(u32, GlyphId)> = mapped_codepoints(font);
    let parallel = mode == ImportMode::Parallel && pairs.len() >= PARALLEL_MIN_GLYPHS;
    if parallel {
        pairs
            .par_iter()
            .filter_map(|(codepoint, glyph_id)| prepare_glyph(font, *codepoint, *glyph_id))
            .collect()
    } else {
        pairs
            .iter()
            .filter_map(|(codepoint, glyph_id)| prepare_glyph(font, *codepoint, *glyph_id))
            .collect()
    }
}

/// Извлекает контуры одного глифа шрифта.
fn prepare_glyph(font: &Font, codepoint: u32, glyph_id: GlyphId) -> Option<PreparedGlyph> {
    let codepoint = char::from_u32(codepoint)?;
    let name = font
        .glyph_name(glyph_id)
        .map(|name| name.to_string())
        .unwrap_or_else(|| default_name(codepoint));
    Some(PreparedGlyph {
        codepoint,
        name,
        advance_width: advance_width(font, glyph_id),
        contours: contours_of_glyph(font, glyph_id),
    })
}

/// Имя глифа по умолчанию, если в шрифте нет таблицы `post`.
fn default_name(codepoint: char) -> String {
    match codepoint {
        'a'..='z' | 'A'..='Z' | '0'..='9' => format!("glyph_{codepoint}"),
        _ => format!("uni{:04X}", codepoint as u32),
    }
}

/// Список пар «код символа — глиф» из таблицы `cmap`.
fn mapped_codepoints(font: &Font) -> Vec<(u32, GlyphId)> {
    let mut pairs: Vec<(u32, GlyphId)> = font.charmap().unicodes().collect();
    pairs.sort_by_key(|(codepoint, _)| *codepoint);
    pairs
}

/// Имя семейства шрифта (для названия проекта).
fn family_name(font: &Font) -> String {
    let names = font.names();
    [NameId::TYPOGRAPHIC_FAMILY_NAME, NameId::FAMILY_NAME]
        .iter()
        .filter_map(|id| names.get(*id))
        .filter_map(|name| name.english_or_first())
        .map(|localized| localized.name().to_string())
        .find(|name| !name.is_empty())
        .unwrap_or_else(|| "Imported".to_string())
}

/// Ширина продвижения глифа в единицах шрифта.
fn advance_width(font: &Font, glyph_id: GlyphId) -> u16 {
    let width = font.glyph_metrics().h_advance(glyph_id);
    if width.is_finite() && width > 0.0 {
        width.round().min(f32::from(u16::MAX)) as u16
    } else {
        0
    }
}

/// Контуры глифа шрифта.
fn contours_of_glyph(font: &Font, glyph_id: GlyphId) -> Vec<fontlord_core::geometry::Contour> {
    let outlines = font.outline_glyphs();
    let Some(outline) = outlines.get(glyph_id) else {
        return Vec::new();
    };
    let mut builder = OutlineBuilder::default();
    let options = DrawOptions::default();
    if outline
        .draw(
            &options,
            DrawMemory::Scratch,
            &mut builder as &mut dyn PathSink,
        )
        .is_err()
    {
        return Vec::new();
    }
    builder.finish().contours
}
