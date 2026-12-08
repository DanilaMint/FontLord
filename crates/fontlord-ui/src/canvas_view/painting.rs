//! Отрисовка холста: сетка, контуры глифа, узлы кривых и «резиновая» фигура.

use gpui::{Bounds, Hsla, Pixels, Window, px};

use fontlord_core::document::ElementId;
use fontlord_core::geometry::{Path, Point as FontPoint, Segment};
use fontlord_core::metrics::{Guideline, GuidelineKind};

use crate::theme::Theme;

use super::tools_logic::{GRID_STEP, TransformFrame, ViewTransform};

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
/// Толщина вертикальной направляющей начала символа в пикселях.
const ORIGIN_GUIDE_THICKNESS: f32 = 1.5;
/// Размер стороны маркера рамки трансформации в пикселях.
const HANDLE_SIZE: f32 = 7.0;
/// Толщина рамки трансформации в пикселях.
const FRAME_THICKNESS: f32 = 1.0;
/// Радиус пиктограммы собственного курсора в пикселях.
const CUSTOM_CURSOR_RADIUS: f32 = 9.0;
/// Толщина линий пиктограммы собственного курсора в пикселях.
const CUSTOM_CURSOR_THICKNESS: f32 = 1.5;

/// Точка на экране в пикселях.
type ScreenPoint = gpui::Point<Pixels>;

/// Собственная пиктограмма курсора, рисуемая на холсте.
#[derive(Clone, Copy, Debug)]
pub enum CustomCursor {
    /// Пиктограмма поворота: дуга со стрелкой.
    Rotate,
    /// Пиктограмма ожидания: кольцо.
    Busy,
}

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
    /// Рамка трансформации выделения.
    pub frame: Option<TransformFrame>,
    /// Углы «резиковой» рамки выделения в экранных координатах.
    pub rubber_band: Option<(FontPoint, FontPoint)>,
    /// Собственная пиктограмма курсора и её положение на экране.
    pub custom_cursor: Option<(CustomCursor, FontPoint)>,
    /// Палитра оформления.
    pub theme: Theme,
}

/// Рисует снимок холста в окне.
pub fn paint_snapshot(window: &mut Window, snapshot: &CanvasSnapshot) {
    paint_grid(window, &snapshot.transform, snapshot.theme.border);
    paint_origin_guide(window, &snapshot.transform, snapshot.theme.accent);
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
    if let Some(frame) = &snapshot.frame {
        paint_transform_frame(window, frame, snapshot.theme.accent);
    }
    if let Some((from, to)) = &snapshot.rubber_band {
        paint_rubber_band(window, *from, *to, snapshot.theme.accent);
    }
    if let Some((kind, position)) = &snapshot.custom_cursor {
        paint_custom_cursor(window, *kind, *position, snapshot.theme.accent);
    }
}

/// Вертикальная направляющая начала символа (x = 0 единиц шрифта).
fn paint_origin_guide(window: &mut Window, transform: &ViewTransform, color: Hsla) {
    let x = transform.to_screen(FontPoint::new(0.0, 0.0)).x;
    paint_rect(
        window,
        x,
        transform.origin.y,
        ORIGIN_GUIDE_THICKNESS,
        transform.height,
        color,
    );
}

/// Рамка трансформации выделения с восемью маркерами.
fn paint_transform_frame(window: &mut Window, frame: &TransformFrame, color: Hsla) {
    let rect = frame.rect;
    let width = rect.max.x - rect.min.x;
    let height = rect.max.y - rect.min.y;
    // Четыре стороны рамки.
    paint_rect(
        window,
        rect.min.x,
        rect.min.y,
        width,
        FRAME_THICKNESS,
        color,
    );
    paint_rect(
        window,
        rect.min.x,
        rect.max.y - FRAME_THICKNESS,
        width,
        FRAME_THICKNESS,
        color,
    );
    paint_rect(
        window,
        rect.min.x,
        rect.min.y,
        FRAME_THICKNESS,
        height,
        color,
    );
    paint_rect(
        window,
        rect.max.x - FRAME_THICKNESS,
        rect.min.y,
        FRAME_THICKNESS,
        height,
        color,
    );
    for (_, point) in &frame.handles {
        paint_rect(
            window,
            point.x - HANDLE_SIZE * 0.5,
            point.y - HANDLE_SIZE * 0.5,
            HANDLE_SIZE,
            HANDLE_SIZE,
            color,
        );
    }
}

/// Прямоугольник «резиковой» рамки выделения.
fn paint_rubber_band(window: &mut Window, from: FontPoint, to: FontPoint, color: Hsla) {
    let min_x = from.x.min(to.x);
    let max_x = from.x.max(to.x);
    let min_y = from.y.min(to.y);
    let max_y = from.y.max(to.y);
    paint_dashed_rect(window, min_x, min_y, max_x - min_x, max_y - min_y, color);
}

/// Собственная пиктограмма курсора: поворот или ожидание.
fn paint_custom_cursor(window: &mut Window, kind: CustomCursor, position: FontPoint, color: Hsla) {
    match kind {
        CustomCursor::Rotate => paint_rotate_icon(window, position, color),
        CustomCursor::Busy => paint_busy_icon(window, position, color),
    }
}

/// Пиктограмма поворота: дуга со стрелкой.
fn paint_rotate_icon(window: &mut Window, position: FontPoint, color: Hsla) {
    let center = screen_point(position);
    let radius = CUSTOM_CURSOR_RADIUS;
    let start = -2.2f32;
    let end = 1.4f32;
    let steps = 16;
    for index in 0..steps {
        let from = start + (end - start) * index as f32 / steps as f32;
        let to = start + (end - start) * (index + 1) as f32 / steps as f32;
        let a = gpui::point(
            px(f32::from(center.x) + from.cos() * radius),
            px(f32::from(center.y) + from.sin() * radius),
        );
        let b = gpui::point(
            px(f32::from(center.x) + to.cos() * radius),
            px(f32::from(center.y) + to.sin() * radius),
        );
        paint_line(window, a, b, CUSTOM_CURSOR_THICKNESS, color);
    }
    // Стрелка на конце дуги.
    let tip = gpui::point(
        px(f32::from(center.x) + end.cos() * radius),
        px(f32::from(center.y) + end.sin() * radius),
    );
    let side = gpui::point(
        px(f32::from(center.x) + (end + 0.45).cos() * radius),
        px(f32::from(center.y) + (end + 0.45).sin() * radius),
    );
    let back = gpui::point(
        px(f32::from(center.x) + (end + 0.2).cos() * (radius - 4.0)),
        px(f32::from(center.y) + (end + 0.2).sin() * (radius - 4.0)),
    );
    paint_triangle(window, tip, side, back, color);
}

/// Пиктограмма ожидания: кольцо.
fn paint_busy_icon(window: &mut Window, position: FontPoint, color: Hsla) {
    let center = screen_point(position);
    let steps = 20;
    for index in 0..steps {
        let from = index as f32 / steps as f32 * std::f32::consts::TAU;
        let to = (index + 1) as f32 / steps as f32 * std::f32::consts::TAU;
        let a = gpui::point(
            px(f32::from(center.x) + from.cos() * CUSTOM_CURSOR_RADIUS),
            px(f32::from(center.y) + from.sin() * CUSTOM_CURSOR_RADIUS),
        );
        let b = gpui::point(
            px(f32::from(center.x) + to.cos() * CUSTOM_CURSOR_RADIUS),
            px(f32::from(center.y) + to.sin() * CUSTOM_CURSOR_RADIUS),
        );
        paint_line(window, a, b, CUSTOM_CURSOR_THICKNESS, color);
    }
}

/// Отрезок на экране заданной толщины.
fn paint_line(
    window: &mut Window,
    from: ScreenPoint,
    to: ScreenPoint,
    thickness: f32,
    color: Hsla,
) {
    let dx = f32::from(to.x) - f32::from(from.x);
    let dy = f32::from(to.y) - f32::from(from.y);
    let length = dx.hypot(dy);
    if length < f32::EPSILON {
        return;
    }
    let nx = -dy / length * thickness * 0.5;
    let ny = dx / length * thickness * 0.5;
    let mut builder = gpui::PathBuilder::default();
    builder.move_to(gpui::point(
        px(f32::from(from.x) + nx),
        px(f32::from(from.y) + ny),
    ));
    builder.line_to(gpui::point(
        px(f32::from(to.x) + nx),
        px(f32::from(to.y) + ny),
    ));
    builder.line_to(gpui::point(
        px(f32::from(to.x) - nx),
        px(f32::from(to.y) - ny),
    ));
    builder.line_to(gpui::point(
        px(f32::from(from.x) - nx),
        px(f32::from(from.y) - ny),
    ));
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Треугольник по трём точкам.
fn paint_triangle(
    window: &mut Window,
    a: ScreenPoint,
    b: ScreenPoint,
    c: ScreenPoint,
    color: Hsla,
) {
    let mut builder = gpui::PathBuilder::default();
    builder.move_to(a);
    builder.line_to(b);
    builder.line_to(c);
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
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
