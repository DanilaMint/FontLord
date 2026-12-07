//! Отрисовка холста: сетка, контуры глифа, узлы кривых и «резиновая» фигура.

use gpui::{Bounds, Hsla, Pixels, Window, px};

use fontlord_core::document::ElementId;
use fontlord_core::geometry::{Path, Point as FontPoint, Segment};
use fontlord_core::metrics::{Guideline, GuidelineKind};

use crate::theme::Theme;

use super::tools_logic::{GRID_STEP, ViewTransform};

/// Число точек, из которых строится круг опорной точки.
const NODE_CIRCLE_POINTS: usize = 12;
/// Радиус кружка опорной точки в пикселях.
const NODE_RADIUS: f32 = 4.0;
/// Толщина базовой линии в пикселях.
const BASELINE_THICKNESS: f32 = 1.5;
/// Толщина прочих направляющих в пикселях.
const GUIDELINE_THICKNESS: f32 = 1.0;
/// Длина штриха пунктирной линии в пикселях.
const DASH_LENGTH: f32 = 6.0;
/// Промежуток между штрихами пунктирной линии в пикселях.
const DASH_GAP: f32 = 4.0;
/// Прозрачность пунктирных направляющих.
const DASHED_ALPHA: f32 = 0.45;
/// Прозрачность границ выносных элементов.
const EXTENDER_ALPHA: f32 = 0.6;

/// Точка на экране в пикселях.
type ScreenPoint = gpui::Point<Pixels>;

/// Элемент глифа, подготовленный к отрисовке.
#[derive(Clone, Debug)]
pub struct ElementDraw {
    /// Идентификатор элемента.
    pub id: ElementId,
    /// Путь элемента в единицах шрифта.
    pub path: Path,
    /// Выделен ли элемент.
    pub selected: bool,
}

/// Данные одного кадра холста.
#[derive(Clone, Debug)]
pub struct CanvasSnapshot {
    /// Преобразование координат.
    pub transform: ViewTransform,
    /// Элементы текущего глифа.
    pub elements: Vec<ElementDraw>,
    /// Опорные точки выделенного контура.
    pub nodes: Vec<FontPoint>,
    /// «Резиновая» фигура или предпросмотр росчерка.
    pub preview: Option<Path>,
    /// Направляющие линии шрифта.
    pub guidelines: Vec<Guideline>,
    /// Палитра оформления.
    pub theme: Theme,
}

/// Рисует снимок холста в окне.
pub fn paint_snapshot(window: &mut Window, snapshot: &CanvasSnapshot) {
    paint_grid(window, &snapshot.transform, snapshot.theme.border);
    paint_guidelines(
        window,
        &snapshot.guidelines,
        &snapshot.transform,
        &snapshot.theme,
    );
    for element in &snapshot.elements {
        let color = if element.selected {
            snapshot.theme.accent
        } else {
            snapshot.theme.canvas_foreground
        };
        paint_glyph_path(window, &element.path, &snapshot.transform, color);
    }
    if let Some(preview) = &snapshot.preview {
        paint_glyph_path(window, preview, &snapshot.transform, snapshot.theme.accent);
    }
    for node in &snapshot.nodes {
        paint_node(window, node, &snapshot.transform, snapshot.theme.accent);
    }
}

/// Базовая сетка холста: линии каждые 100 единиц шрифта.
fn paint_grid(window: &mut Window, transform: &ViewTransform, color: Hsla) {
    let step = GRID_STEP * transform.zoom;
    // Слишком мелкая сетка только засоряет холст.
    if step < 6.0 {
        return;
    }

    let top = transform.origin.y;
    let bottom = transform.origin.y + transform.height;
    let left = transform.origin.x;
    let right = transform.origin.x + transform.width;

    let first_x = grid_origin(transform.pan.x);
    let mut index = 0;
    loop {
        let x = transform.origin.x
            + (first_x - transform.pan.x + index as f32 * GRID_STEP) * transform.zoom;
        index += 1;
        if x > right {
            break;
        }
        if x >= left {
            paint_rect(window, x, top, 1.0, bottom - top, color);
        }
        if index > 512 {
            break;
        }
    }

    let first_y = grid_origin(transform.pan.y);
    let mut index = 0;
    loop {
        let y = transform.origin.y + transform.height
            - (first_y - transform.pan.y + index as f32 * GRID_STEP) * transform.zoom;
        index += 1;
        if y < top {
            break;
        }
        if y <= bottom {
            paint_rect(window, left, y, right - left, 1.0, color);
        }
        if index > 512 {
            break;
        }
    }
}

/// Наименьшее кратное шага сетки, не превосходящее значения.
fn grid_origin(value: f32) -> f32 {
    (value / GRID_STEP).floor() * GRID_STEP
}

/// Заливка контуров глифа цветом.
fn paint_glyph_path(window: &mut Window, path: &Path, transform: &ViewTransform, color: Hsla) {
    let Some(screen_path) = build_gpui_path(path, transform) else {
        return;
    };
    window.paint_path(screen_path, color);
}

/// Опорная точка кривой — небольшой круг.
fn paint_node(window: &mut Window, node: &FontPoint, transform: &ViewTransform, color: Hsla) {
    let center: ScreenPoint = screen_point(transform.to_screen(*node));
    let Some(path) = build_circle(center, NODE_RADIUS) else {
        return;
    };
    window.paint_path(path, color);
}

/// Прямоугольник на экране.
fn paint_rect(window: &mut Window, x: f32, y: f32, width: f32, height: f32, color: Hsla) {
    let Some(path) = build_rect(x, y, width, height) else {
        return;
    };
    window.paint_path(path, color);
}

/// Пунктирная горизонтальная линия на экране: штрих и промежуток.
fn paint_dashed_rect(window: &mut Window, x: f32, y: f32, width: f32, height: f32, color: Hsla) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let mut start = 0.0;
    while start < width {
        let dash = DASH_LENGTH.min(width - start);
        paint_rect(window, x + start, y, dash, height, color);
        start += DASH_LENGTH + DASH_GAP;
    }
}

/// Цвет с изменённой прозрачностью.
fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    let mut faded = color;
    faded.a = alpha;
    faded
}

/// Направляющие линии шрифта: базовая, высоты строчных и прописных, выносные.
fn paint_guidelines(
    window: &mut Window,
    guidelines: &[Guideline],
    transform: &ViewTransform,
    theme: &Theme,
) {
    let left = transform.origin.x;
    let width = transform.width;
    for guideline in guidelines {
        let y = transform.to_screen(FontPoint::new(0.0, guideline.y)).y;
        match guideline.kind {
            GuidelineKind::Baseline => {
                paint_rect(window, left, y, width, BASELINE_THICKNESS, theme.accent);
            }
            GuidelineKind::XHeight | GuidelineKind::CapHeight => {
                paint_dashed_rect(
                    window,
                    left,
                    y,
                    width,
                    GUIDELINE_THICKNESS,
                    with_alpha(theme.accent, DASHED_ALPHA),
                );
            }
            GuidelineKind::Ascender | GuidelineKind::Descender => {
                paint_rect(
                    window,
                    left,
                    y,
                    width,
                    GUIDELINE_THICKNESS,
                    with_alpha(theme.text_muted, EXTENDER_ALPHA),
                );
            }
        }
    }
}

/// Строит путь GPUI по контурам глифа.
///
/// Заливка идёт по правилу nonzero: перекрывающиеся контуры объединяются, а не
/// вычитаются друг из друга.
fn build_gpui_path(path: &Path, transform: &ViewTransform) -> Option<gpui::Path<Pixels>> {
    let mut builder = crate::fill::path_builder();
    let mut has_contours = false;
    for contour in &path.contours {
        if contour.segments.is_empty() {
            continue;
        }
        builder.move_to(screen_point(transform.to_screen(contour.start)));
        for segment in &contour.segments {
            match segment {
                Segment::Line(to) => {
                    builder.line_to(screen_point(transform.to_screen(*to)));
                }
                Segment::Quad(control, to) => {
                    builder.curve_to(
                        screen_point(transform.to_screen(*to)),
                        screen_point(transform.to_screen(*control)),
                    );
                }
                Segment::Cubic(control_a, control_b, to) => {
                    builder.cubic_bezier_to(
                        screen_point(transform.to_screen(*to)),
                        screen_point(transform.to_screen(*control_a)),
                        screen_point(transform.to_screen(*control_b)),
                    );
                }
            }
        }
        if contour.closed {
            builder.close();
        }
        has_contours = true;
    }
    if !has_contours {
        return None;
    }
    builder.build().ok()
}

/// Прямоугольник на экране как путь GPUI.
fn build_rect(x: f32, y: f32, width: f32, height: f32) -> Option<gpui::Path<Pixels>> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut builder = gpui::PathBuilder::default();
    builder.move_to(gpui::point(px(x), px(y)));
    builder.line_to(gpui::point(px(x + width), px(y)));
    builder.line_to(gpui::point(px(x + width), px(y + height)));
    builder.line_to(gpui::point(px(x), px(y + height)));
    builder.close();
    builder.build().ok()
}

/// Круг на экране как путь GPUI.
fn build_circle(center: ScreenPoint, radius: f32) -> Option<gpui::Path<Pixels>> {
    if radius <= 0.0 {
        return None;
    }
    let mut builder = gpui::PathBuilder::default();
    let mut points: Vec<ScreenPoint> = Vec::with_capacity(NODE_CIRCLE_POINTS);
    for index in 0..NODE_CIRCLE_POINTS {
        let angle = index as f32 / NODE_CIRCLE_POINTS as f32 * std::f32::consts::TAU;
        points.push(gpui::point(
            px(f32::from(center.x) + angle.cos() * radius),
            px(f32::from(center.y) + angle.sin() * radius),
        ));
    }
    builder.add_polygon(&points, true);
    builder.build().ok()
}

/// Точка единиц шрифта в экранных координатах.
fn screen_point(point: FontPoint) -> ScreenPoint {
    gpui::point(px(point.x), px(point.y))
}

/// Границы холста в окне (для отладки и тестов).
pub fn canvas_bounds(bounds: Bounds<Pixels>) -> (FontPoint, f32, f32) {
    (
        FontPoint::new(f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    )
}
