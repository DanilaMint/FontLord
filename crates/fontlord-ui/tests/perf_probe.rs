//! Измерение стоимости отрисовки интерфейса (временный замер).
//!
//! Тест не проверяет поведение, а только измеряет время одного кадра:
//! столько стоит перерисовка панелей и холста при типовом проекте.

use std::time::Instant;

use gpui::{AppContext, TestAppContext};

use fontlord_core::document::{ElementKind, Glyph, Project};
use fontlord_core::geometry::Point;
use fontlord_core::tools::shapes;
use fontlord_ui::app::RootView;
use fontlord_ui::state::AppState;

/// Проект с заданным числом глифов и элементов в каждом.
fn sample_project(glyphs: usize, elements: usize) -> Project {
    let mut project = Project::default();
    let mut next_id = 1u64;
    for index in 0..glyphs {
        let codepoint = char::from_u32(0x41 + index as u32).unwrap_or('A');
        let mut glyph = Glyph::new(codepoint);
        for element in 0..elements {
            let x = (element % 8) as f32 * 120.0;
            let y = (element / 8) as f32 * 120.0;
            let path = shapes::circle(Point::new(x, y), 50.0);
            glyph.add_element(ElementKind::Brush, path, &mut next_id);
        }
        glyph.update_advance_width(50);
        project.glyphs.push(glyph);
    }
    project
}

/// Время одного кадра окна с интерфейсом.
fn measure(cx: &mut TestAppContext, project: Project, frames: usize) -> f32 {
    let (view, visual) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| {
            let mut state = AppState::new();
            state.project = project;
            state
        });
        RootView::new(state, cx)
    });
    let _ = &view;
    // Первая отрисовка — прогрев (создаёт кэши и маски).
    visual.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let start = Instant::now();
    for _ in 0..frames {
        visual.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }
    start.elapsed().as_secs_f32() * 1000.0 / frames as f32
}

#[gpui::test]
fn measure_frame_time(cx: &mut TestAppContext) {
    let small = measure(cx, sample_project(4, 8), 20);
    let big = measure(cx, sample_project(30, 40), 20);
    println!("кадр (4 глифа): {small:.2} мс");
    println!("кадр (30 глифов по 40 элементов): {big:.2} мс");
}

#[gpui::test]
fn measure_glyph_picker_range(cx: &mut TestAppContext) {
    // Полный диапазон Unicode: самый тяжёлый сценарий панели выбора глифа.
    let mut state = AppState::new();
    state.glyph_range = Some((0x0000, 0x10FFFF));
    state.glyph_range_page = 5000;
    let (view, visual) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| state);
        RootView::new(state, cx)
    });
    let _ = &view;
    visual.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let start = Instant::now();
    for _ in 0..10 {
        visual.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }
    let per_frame = start.elapsed().as_secs_f32() * 100.0;
    println!("кадр с полным диапазоном Unicode: {per_frame:.2} мс");
}

#[gpui::test]
fn measure_panels_separately(cx: &mut TestAppContext) {
    // Пустой проект и только панель рисования: базовая стоимость кадра.
    let baseline = measure_with_layout(cx, sample_project(4, 8), |layout| {
        layout.left.clear();
        layout.right.clear();
    });
    // Панель выбора глифа с сеткой символов.
    let with_picker = measure_with_layout(cx, sample_project(4, 8), |layout| {
        layout.right.clear();
    });
    println!("кадр без панели выбора глифа: {baseline:.2} мс");
    println!("кадр с панелью выбора глифа: {with_picker:.2} мс");
}

/// Кадр с изменённой раскладкой дока.
fn measure_with_layout(
    cx: &mut TestAppContext,
    project: Project,
    change: impl Fn(&mut fontlord_ui::dock::DockLayout),
) -> f32 {
    let (view, visual) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| {
            let mut state = AppState::new();
            state.project = project;
            state
        });
        let mut view = RootView::new(state, cx);
        let mut layout = view.layout().clone();
        change(&mut layout);
        view.set_layout(layout);
        view
    });
    let _ = &view;
    visual.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let start = Instant::now();
    for _ in 0..20 {
        visual.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }
    start.elapsed().as_secs_f32() * 1000.0 / 20.0
}

#[gpui::test]
fn measure_canvas_cost(cx: &mut TestAppContext) {
    // Пустой проект: холст почти ничего не рисует.
    let empty = measure_with_layout(cx, sample_project(1, 1), |layout| {
        layout.left.clear();
        layout.right.clear();
    });
    // Один глиф, но много элементов: холст рисует много контуров.
    let heavy = measure_with_layout(cx, sample_project(1, 300), |layout| {
        layout.left.clear();
        layout.right.clear();
    });
    println!("кадр с лёгким холстом: {empty:.2} мс");
    println!("кадр с тяжёлым холстом (300 элементов): {heavy:.2} мс");
}

#[gpui::test]
fn measure_snapshot_work(_cx: &mut TestAppContext) {
    let project = sample_project(1, 300);
    let glyph = project.glyphs.first().expect("глиф есть");
    let start = Instant::now();
    for _ in 0..100 {
        let cloned: Vec<_> = glyph.elements.iter().map(|e| e.path.clone()).collect();
        std::hint::black_box(cloned);
    }
    let clone_ms = start.elapsed().as_secs_f32() * 10.0;
    println!("клонирование 300 путей: {clone_ms:.3} мс на кадр");

    // Построение ломаной контуров (как при отрисовке).
    let start = Instant::now();
    for _ in 0..100 {
        let flat: Vec<Vec<Vec<fontlord_core::geometry::Point>>> =
            glyph.elements.iter().map(|e| e.path.flatten(8)).collect();
        std::hint::black_box(flat);
    }
    let flatten_ms = start.elapsed().as_secs_f32() * 10.0;
    println!("построение ломаных 300 контуров: {flatten_ms:.3} мс на кадр");
}

#[gpui::test]
fn measure_path_building(_cx: &mut TestAppContext) {
    let project = sample_project(1, 300);
    let glyph = project.glyphs.first().expect("глиф есть");
    let start = Instant::now();
    for _ in 0..50 {
        let mut builder = gpui::PathBuilder::default();
        for element in &glyph.elements {
            for contour in &element.path.contours {
                builder.move_to(gpui::point(
                    gpui::px(contour.start.x),
                    gpui::px(contour.start.y),
                ));
                for segment in &contour.segments {
                    match segment {
                        fontlord_core::geometry::Segment::Line(to) => {
                            builder.line_to(gpui::point(gpui::px(to.x), gpui::px(to.y)));
                        }
                        fontlord_core::geometry::Segment::Quad(control, to) => {
                            builder.curve_to(
                                gpui::point(gpui::px(to.x), gpui::px(to.y)),
                                gpui::point(gpui::px(control.x), gpui::px(control.y)),
                            );
                        }
                        fontlord_core::geometry::Segment::Cubic(a, b, to) => {
                            builder.cubic_bezier_to(
                                gpui::point(gpui::px(to.x), gpui::px(to.y)),
                                gpui::point(gpui::px(a.x), gpui::px(a.y)),
                                gpui::point(gpui::px(b.x), gpui::px(b.y)),
                            );
                        }
                    }
                }
                builder.close();
            }
        }
        let path = builder.build().ok();
        std::hint::black_box(path);
    }
    let per_frame = start.elapsed().as_secs_f32() * 1000.0 / 50.0;
    println!("построение путей GPUI для 300 элементов: {per_frame:.3} мс на кадр");
}
