//! Панель превью: строка текста, размер в пунктах и отрисовка глифов.
//!
//! Текст рисуется контурами глифов проекта — без сборки шрифта.

use fontlord_core::document::{Glyph, Ligature, Project};
use fontlord_core::geometry::Point;
use gpui::{App, Entity, IntoElement, ParentElement, Styled, Window, canvas, div, px};

use crate::panels::{FieldSetter, FieldSpec, t, text_field};
use crate::state::AppState;
use crate::theme::Theme;

/// Число шагов аппроксимации кривых при построении ломаных.
const FLATTEN_STEPS: u32 = 8;

/// Минимальный размер превью в пунктах.
const MIN_SIZE_PT: u32 = 1;

/// Максимальный размер превью в пунктах.
const MAX_SIZE_PT: u32 = 400;

/// Число пикселей в одном пункте (экранное разрешение 72 dpi).
const PIXELS_PER_POINT: f32 = 1.0;

/// Контуры одного глифа в единицах шрифта.
struct GlyphShape {
    /// Ломаные контуров глифа.
    contours: Vec<Vec<Point>>,
    /// Ширина продвижения в единицах шрифта.
    advance: f32,
}

/// Отрисовка панели превью.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let language = state.read(cx).language;
    let preview_text = state.read(cx).preview_text.clone();
    let size_text = state.read(cx).preview_size.clone();
    let (project, units_per_em, ascender) = {
        let snapshot = state.read(cx);
        (
            snapshot.project.clone(),
            snapshot.project.units_per_em,
            snapshot.project.ascender,
        )
    };

    let text_placeholder = t(language, "preview-text-placeholder");
    let size_placeholder = t(language, "preview-size-placeholder");
    let text_focus = state.update(cx, |state, cx| {
        state
            .preview_text_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });
    let size_focus = state.update(cx, |state, cx| {
        state
            .preview_size_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });

    let size_pt = size_text
        .trim()
        .parse::<u32>()
        .unwrap_or(MIN_SIZE_PT)
        .clamp(MIN_SIZE_PT, MAX_SIZE_PT);
    let shapes = preview_shapes(&project, &preview_text);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .w_full()
        .child(text_field(
            state,
            FieldSpec {
                selector: "preview-text",
                value: preview_text,
                placeholder: text_placeholder,
                focus: text_focus,
                getter: Box::new(|state: &AppState| state.preview_text.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.preview_text = value;
                }) as FieldSetter,
            },
            theme,
            window,
            cx,
        ))
        .child(text_field(
            state,
            FieldSpec {
                selector: "preview-size",
                value: size_text,
                placeholder: size_placeholder,
                focus: size_focus,
                getter: Box::new(|state: &AppState| state.preview_size.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.preview_size = value;
                }) as FieldSetter,
            },
            theme,
            window,
            cx,
        ))
        .child(preview_canvas(
            shapes,
            units_per_em,
            ascender,
            size_pt,
            theme,
        ))
}

/// Холст превью одного глифа.
///
/// Используется панелью лигатур, чтобы показать глиф выбранной лигатуры.
pub fn glyph_canvas(
    glyph: &Glyph,
    units_per_em: u16,
    ascender: i16,
    size_pt: u32,
    theme: Theme,
) -> impl IntoElement {
    preview_canvas(
        vec![shape_of(glyph)],
        units_per_em,
        ascender,
        size_pt,
        theme,
    )
}

/// Холст превью: контуры глифов, расставленные по ширине продвижения.
fn preview_canvas(
    shapes: Vec<GlyphShape>,
    units_per_em: u16,
    ascender: i16,
    size_pt: u32,
    theme: Theme,
) -> impl IntoElement {
    let em_px = size_pt as f32 * PIXELS_PER_POINT;
    let scale = if units_per_em > 0 {
        em_px / units_per_em as f32
    } else {
        0.0
    };
    let ascender_px = ascender as f32 * scale;
    let color = theme.canvas_foreground;

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _prepaint, window, _cx| {
            let baseline = bounds.top() + gpui::px(ascender_px);
            let mut x = bounds.left();
            for shape in &shapes {
                for contour in &shape.contours {
                    let Some(path) = contour_path(contour, x, baseline, scale) else {
                        continue;
                    };
                    window.paint_path(path, color);
                }
                x += gpui::px(shape.advance * scale);
            }
        },
    )
    .w_full()
    .h(px(140.0))
    .bg(theme.canvas_background)
    .rounded_sm()
    .border_1()
    .border_color(theme.border)
}

/// Путь одного контура в экранных координатах.
fn contour_path(
    contour: &[Point],
    origin_x: gpui::Pixels,
    baseline: gpui::Pixels,
    scale: f32,
) -> Option<gpui::Path<gpui::Pixels>> {
    let first = contour.first()?;
    // Заливка по правилу nonzero: наложенные контуры объединяются.
    let mut builder = crate::fill::path_builder();
    builder.move_to(gpui::point(
        origin_x + gpui::px(first.x * scale),
        baseline - gpui::px(first.y * scale),
    ));
    for point in &contour[1..] {
        builder.line_to(gpui::point(
            origin_x + gpui::px(point.x * scale),
            baseline - gpui::px(point.y * scale),
        ));
    }
    builder.close();
    builder.build().ok()
}

/// Контуры глифов строки текста с учётом лигатур проекта.
fn preview_shapes(project: &Project, text: &str) -> Vec<GlyphShape> {
    let mut result = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if let Some(glyph) = match_ligature(project, &mut chars, character) {
            result.push(shape_of(&glyph));
            continue;
        }
        if let Some(glyph) = project.glyph(character) {
            result.push(shape_of(glyph));
        }
    }
    result
}

/// Подставляет лигатуру вместо последовательности символов, если она есть.
fn match_ligature(
    project: &Project,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    first: char,
) -> Option<Glyph> {
    let mut best: Option<&Ligature> = None;
    for ligature in &project.ligatures {
        let Some((first_component, rest)) = ligature.components.split_first() else {
            continue;
        };
        if *first_component != first {
            continue;
        }
        let mut probe = chars.clone();
        let mut matches = true;
        for expected in rest {
            let Some(actual) = probe.next() else {
                matches = false;
                break;
            };
            if actual != *expected {
                matches = false;
                break;
            }
        }
        if matches
            && best.is_none_or(|current| current.components.len() < ligature.components.len())
        {
            best = Some(ligature);
        }
    }
    let ligature = best?;
    for _ in &ligature.components[1..] {
        chars.next();
    }
    Some(ligature.glyph.clone())
}

/// Контуры и ширина продвижения одного глифа.
fn shape_of(glyph: &Glyph) -> GlyphShape {
    let mut contours = Vec::new();
    for element in &glyph.elements {
        for contour in element.path.flatten(FLATTEN_STEPS) {
            if contour.len() >= 2 {
                contours.push(contour);
            }
        }
    }
    let advance = if glyph.advance_width > 0 {
        glyph.advance_width as f32
    } else {
        glyph.bounds().map(|bounds| bounds.width()).unwrap_or(0.0)
    };
    GlyphShape { contours, advance }
}
