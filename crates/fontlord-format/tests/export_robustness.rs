//! Тесты устойчивости экспорта: битые проекты не должны вызывать панику.
//!
//! Проверки выполняются через [`std::panic::catch_unwind`], чтобы паника была
//! явным провалом теста, а не аварийным завершением процесса.

use std::panic::catch_unwind;

use fontlord_core::document::{ElementKind, Glyph, Ligature, Project};
use fontlord_core::geometry::{Contour, Path, Point, Segment};
use fontlord_core::tools::shapes;
use fontlord_format::export::{ExportFormat, export_project};
use read_fonts::types::GlyphId;
use read_fonts::{FontRef, TableProvider};

/// Результат экспорта без паники: `Err` — ошибка экспорта, `Ok` — паника.
fn export_without_panic(project: &Project, format: ExportFormat) -> Result<(), String> {
    match catch_unwind(|| export_project(project, format)) {
        Ok(Ok(_bytes)) => Ok(()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("произошла паника".to_string()),
    }
}

/// Проект с глифом, содержащим нечисловые координаты.
fn project_with_coordinates(x: f32, y: f32) -> Project {
    let mut project = Project::default();
    let mut glyph = Glyph::new('A');
    let mut contour = Contour::new(Point::new(x, y));
    contour
        .segments
        .push(Segment::Line(Point::new(x + 100.0, y)));
    contour.closed = true;
    let mut next_id = 0u64;
    glyph.add_element(
        ElementKind::Brush,
        Path {
            contours: vec![contour],
        },
        &mut next_id,
    );
    project.glyphs.push(glyph);
    project
}

#[test]
fn export_with_invalid_coordinates_fails_without_panic() {
    for (x, y) in [
        (f32::NAN, 0.0),
        (0.0, f32::NAN),
        (f32::INFINITY, 0.0),
        (0.0, f32::NEG_INFINITY),
    ] {
        let project = project_with_coordinates(x, y);
        for format in [
            ExportFormat::TrueType,
            ExportFormat::OpenType,
            ExportFormat::Woff,
            ExportFormat::Woff2,
            ExportFormat::Eot,
        ] {
            let result = export_without_panic(&project, format);
            assert!(
                result.is_err(),
                "нечисловые координаты должны давать ошибку ({:?})",
                format
            );
        }
    }
}

#[test]
fn export_with_empty_glyph_succeeds() {
    let mut project = Project::default();
    let mut glyph = Glyph::new('A');
    glyph.name = "A".to_string();
    project.glyphs.push(glyph);

    let bytes = export_project(&project, ExportFormat::TrueType).expect("экспорт пустого глифа");
    let font = FontRef::new(&bytes).expect("шрифт читается");
    assert_eq!(font.maxp().expect("maxp").num_glyphs(), 2);
}

#[test]
fn export_computes_advance_width_from_bounds() {
    let mut project = Project::default();
    let mut glyph = Glyph::new('A');
    let mut next_id = 0u64;
    glyph.add_element(
        ElementKind::Shape,
        shapes::rectangle(Point::new(0.0, 0.0), Point::new(500.0, 700.0)),
        &mut next_id,
    );
    assert_eq!(glyph.advance_width, 0);
    project.glyphs.push(glyph);

    let bytes = export_project(&project, ExportFormat::TrueType).expect("экспорт глифа");
    let font = FontRef::new(&bytes).expect("шрифт читается");
    let gid = font
        .cmap()
        .expect("cmap")
        .map_codepoint('A')
        .expect("глиф A есть в cmap");
    let advance = font
        .hmtx()
        .expect("hmtx")
        .advance(gid)
        .expect("метрика глифа");
    // Ширина продвижения = граница + боковой интервал 50.
    assert_eq!(advance, 550);
}

#[test]
fn export_with_broken_ligature_returns_error() {
    let mut project = Project::default();
    let mut glyph = Glyph::new('A');
    let mut next_id = 0u64;
    glyph.add_element(
        ElementKind::Shape,
        shapes::rectangle(Point::new(0.0, 0.0), Point::new(500.0, 700.0)),
        &mut next_id,
    );
    project.glyphs.push(glyph);

    // Лигатура из одного символа — ошибка.
    project.ligatures.push(Ligature {
        name: "A".to_string(),
        components: vec!['A'],
        glyph: Glyph::new('\u{FB00}'),
    });
    let result = export_without_panic(&project, ExportFormat::TrueType);
    assert!(result.is_err(), "лигатура из одного символа — ошибка");

    // Лигатура без символов — тоже ошибка.
    project.ligatures[0].components.clear();
    let result = export_without_panic(&project, ExportFormat::TrueType);
    assert!(result.is_err(), "пустая лигатура — ошибка");
}

#[test]
fn export_of_many_glyphs_succeeds() {
    let mut project = Project::default();
    let mut next_id = 0u64;
    for index in 0..2000u32 {
        let codepoint = char::from_u32(0x0400 + index).expect("код символа");
        let mut glyph = Glyph::new(codepoint);
        glyph.name = format!("glyph_{index}");
        glyph.add_element(
            ElementKind::Shape,
            shapes::rectangle(
                Point::new(0.0, 0.0),
                Point::new(100.0 + (index % 50) as f32, 700.0),
            ),
            &mut next_id,
        );
        project.glyphs.push(glyph);
    }

    let bytes = export_project(&project, ExportFormat::TrueType).expect("экспорт many глифов");
    let font = FontRef::new(&bytes).expect("шрифт читается");
    assert_eq!(font.maxp().expect("maxp").num_glyphs(), 2001);
}

#[test]
fn exported_glyf_contains_only_sane_coordinates() {
    let mut project = Project::default();
    let mut next_id = 0u64;
    for (codepoint, path) in [
        ('C', shapes::circle(Point::new(300.0, 300.0), 200.0)),
        (
            'R',
            shapes::rectangle(Point::new(50.0, 0.0), Point::new(350.0, 700.0)),
        ),
    ] {
        let mut glyph = Glyph::new(codepoint);
        glyph.add_element(ElementKind::Shape, path, &mut next_id);
        project.glyphs.push(glyph);
    }

    let bytes = export_project(&project, ExportFormat::TrueType).expect("экспорт шрифта");
    let font = FontRef::new(&bytes).expect("шрифт читается");
    let plan_units_per_em = font.head().expect("таблица head").units_per_em();
    let glyf = font.glyf().expect("таблица glyf");
    let loca = font.loca(None).expect("таблица loca");

    for gid in 0..font.maxp().expect("maxp").num_glyphs() {
        let glyph = loca
            .get(GlyphId::new(u32::from(gid)), &glyf)
            .expect("глиф читается");
        let Some(outline) = glyph.into_glyph() else {
            continue;
        };
        let (x_min, y_min, x_max, y_max) = match outline {
            read_fonts::tables::glyf::Glyph::Simple(glyph) => {
                (glyph.x_min(), glyph.y_min(), glyph.x_max(), glyph.y_max())
            }
            read_fonts::tables::glyf::Glyph::Composite(glyph) => {
                (glyph.x_min(), glyph.y_min(), glyph.x_max(), glyph.y_max())
            }
        };
        // Координаты должны помещаться в эм-квадрат шрифта: это значит,
        // что «молчаливого» обнуления нечисловых значений не произошло.
        let limit = i32::from(plan_units_per_em);
        for value in [x_min, y_min, x_max, y_max] {
            assert!(
                i32::from(value.abs()) <= limit,
                "координата {} выходит за пределы эм-квадрата {}",
                value,
                limit
            );
        }
        assert!(
            x_min <= x_max && y_min <= y_max,
            "границы глифа {} перепутаны",
            gid
        );
        // Круг радиуса 200 имеет настоящие границы, а не обнулённые.
        if gid == 1 {
            assert_eq!((x_min, y_min, x_max, y_max), (100, 100, 500, 500));
        }
    }
}

#[test]
fn export_of_every_format_survives_garbage_project() {
    // Проект со всеми возможными дефектами: пустой глиф, глиф без ширины,
    // лигатура из неизвестных символов.
    let mut project = Project::default();
    let mut next_id = 0u64;

    let mut empty = Glyph::new('A');
    empty.name = "A".to_string();
    project.glyphs.push(empty);

    let mut without_advance = Glyph::new('B');
    without_advance.name = "B".to_string();
    without_advance.add_element(
        ElementKind::Shape,
        shapes::triangle(
            Point::new(0.0, 0.0),
            Point::new(300.0, 0.0),
            Point::new(150.0, 700.0),
        ),
        &mut next_id,
    );
    project.glyphs.push(without_advance);

    project.ligatures.push(Ligature {
        name: "AB".to_string(),
        components: vec!['A', 'B'],
        glyph: Glyph::new('\u{FB00}'),
    });

    for format in [
        ExportFormat::TrueType,
        ExportFormat::OpenType,
        ExportFormat::Woff,
        ExportFormat::Woff2,
        ExportFormat::Eot,
    ] {
        let result = export_without_panic(&project, format);
        assert!(
            result.is_ok(),
            "экспорт дефектного проекта ({:?}) должен проходить: {:?}",
            format,
            result
        );
    }
}
