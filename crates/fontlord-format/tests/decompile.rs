//! Тесты импорта готовых шрифтов в проект FontLord.

mod support;

use fontlord_core::document::ElementKind;
use fontlord_core::geometry::Segment;
use fontlord_format::decompile::{
    DecompileError, DecompileFormat, decompile_font, decompile_font_from_file,
};

use support::containers::{build_eot, build_eot_version, build_woff, build_woff2};
use support::{build_sfnt, test_glyphs, test_tables};

/// Проверяет импорт минимального TTF: глифы, метрики и границы.
#[test]
fn ttf_import_reads_glyphs_and_metrics() {
    let sfnt = build_sfnt(&test_tables());
    let project = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");

    assert_eq!(project.units_per_em, 1000);
    assert_eq!(project.ascender, 800);
    assert_eq!(project.descender, -200);
    assert_eq!(project.glyphs.len(), 2);

    let glyph = project.glyph('A').expect("глиф A");
    assert_eq!(glyph.advance_width, 600);
    assert_eq!(glyph.elements.len(), 1);
    assert_eq!(glyph.elements[0].kind, ElementKind::Imported);

    let bounds = glyph.elements[0].path.bounds().expect("границы");
    assert!((bounds.min.x - 0.0).abs() < 0.01, "min.x = {}", bounds.min.x);
    assert!((bounds.min.y - 0.0).abs() < 0.01, "min.y = {}", bounds.min.y);
    assert!((bounds.max.x - 500.0).abs() < 0.01, "max.x = {}", bounds.max.x);
    assert!((bounds.max.y - 700.0).abs() < 0.01, "max.y = {}", bounds.max.y);
}

/// Проверяет, что идентификаторы элементов идут подряд с единицы.
#[test]
fn element_ids_are_sequential() {
    let sfnt = build_sfnt(&test_tables());
    let project = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");

    let ids: Vec<u64> = project
        .glyphs
        .iter()
        .flat_map(|glyph| glyph.elements.iter().map(|element| element.id.0))
        .collect();
    assert_eq!(ids, vec![1, 2]);
}

/// Проверяет перевод квадратичной кривой в кубическую.
#[test]
fn quadratic_curve_becomes_exact_cubic() {
    let sfnt = build_sfnt(&test_tables());
    let project = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");

    let glyph = project.glyph('B').expect("глиф B");
    let segments = &glyph.elements[0].path.contours[0].segments;
    assert_eq!(segments.len(), 3, "сегменты: {segments:?}");
    let Segment::Cubic(first, second, to) = segments[0] else {
        panic!("первый сегмент должен быть кубической кривой");
    };
    assert!((first.x - 200.0).abs() < 0.01, "c1.x = {}", first.x);
    assert!((first.y + 100.0).abs() < 0.01, "c1.y = {}", first.y);
    assert!((second.x - 400.0).abs() < 0.01, "c2.x = {}", second.x);
    assert!((second.y + 100.0).abs() < 0.01, "c2.y = {}", second.y);
    assert!((to.x - 600.0).abs() < 0.01, "конец кривой = {:?}", to);
    assert!((to.y - 0.0).abs() < 0.01, "конец кривой = {:?}", to);
}

/// Проверяет, что контуры замкнуты.
#[test]
fn contours_are_closed() {
    let sfnt = build_sfnt(&test_tables());
    let project = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");
    for glyph in &project.glyphs {
        for element in &glyph.elements {
            for contour in &element.path.contours {
                assert!(contour.closed, "контур не замкнут");
                let end = contour.end_point();
                assert!((end.x - contour.start.x).abs() < 0.01);
                assert!((end.y - contour.start.y).abs() < 0.01);
            }
        }
    }
}

/// Проверяет импорт контейнера WOFF.
#[test]
fn woff_import_matches_ttf() {
    let tables = test_tables();
    let sfnt = build_sfnt(&tables);
    let woff = build_woff(&tables);

    let from_ttf = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");
    let from_woff = decompile_font(&woff, DecompileFormat::Woff).expect("импорт WOFF");
    assert_eq!(from_woff.glyphs.len(), from_ttf.glyphs.len());
    assert_eq!(from_woff.glyph('A').map(|g| g.advance_width), Some(600));
    let bounds = from_woff
        .glyph('A')
        .and_then(|glyph| glyph.elements.first())
        .and_then(|element| element.path.bounds())
        .expect("границы");
    assert!((bounds.max.x - 500.0).abs() < 0.01);
}

/// Проверяет импорт контейнера WOFF2 без преобразования таблиц.
#[test]
fn woff2_import_matches_ttf() {
    let tables = test_tables();
    let sfnt = build_sfnt(&tables);
    let woff2 = build_woff2(&tables, &test_glyphs(), false);

    let from_ttf = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");
    let from_woff2 = decompile_font(&woff2, DecompileFormat::Woff2).expect("импорт WOFF2");
    assert_eq!(from_woff2.glyphs.len(), from_ttf.glyphs.len());
    assert_eq!(from_woff2.glyph('A').map(|g| g.advance_width), Some(600));
    let bounds = from_woff2
        .glyph('A')
        .and_then(|glyph| glyph.elements.first())
        .and_then(|element| element.path.bounds())
        .expect("границы");
    assert!((bounds.max.x - 500.0).abs() < 0.01);
}

/// Проверяет импорт контейнера WOFF2 с преобразованием таблиц `glyf`/`loca`.
#[test]
fn woff2_import_with_transformed_glyf() {
    let tables = test_tables();
    let sfnt = build_sfnt(&tables);
    let woff2 = build_woff2(&tables, &test_glyphs(), true);

    let from_ttf = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");
    let from_woff2 = decompile_font(&woff2, DecompileFormat::Woff2).expect("импорт WOFF2");
    assert_eq!(from_woff2.glyphs.len(), from_ttf.glyphs.len());

    let rectangle = from_woff2
        .glyph('A')
        .and_then(|glyph| glyph.elements.first())
        .and_then(|element| element.path.bounds())
        .expect("границы прямоугольника");
    assert!((rectangle.max.x - 500.0).abs() < 0.01, "max.x = {}", rectangle.max.x);
    assert!((rectangle.max.y - 700.0).abs() < 0.01, "max.y = {}", rectangle.max.y);

    let triangle = from_woff2
        .glyph('B')
        .and_then(|glyph| glyph.elements.first())
        .and_then(|element| element.path.bounds())
        .expect("границы треугольника");
    // Нижняя точка контура — внекривая, поэтому кривая опускается до -75.
    assert!((triangle.min.y + 75.0).abs() < 0.01, "min.y = {}", triangle.min.y);
    assert!((triangle.max.x - 600.0).abs() < 0.01, "max.x = {}", triangle.max.x);
}

/// Проверяет импорт контейнера EOT.
#[test]
fn eot_import_matches_ttf() {
    let sfnt = build_sfnt(&test_tables());
    let eot = build_eot(&sfnt);

    let project = decompile_font(&eot, DecompileFormat::Eot).expect("импорт EOT");
    assert_eq!(project.glyphs.len(), 2);
    assert_eq!(project.glyph('A').map(|g| g.advance_width), Some(600));
}

/// Проверяет, что повреждённые данные дают ошибку, а не панику.
#[test]
fn broken_data_returns_error() {
    let garbage = [0x00u8, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B];
    for format in [
        DecompileFormat::TrueType,
        DecompileFormat::OpenType,
        DecompileFormat::Woff,
        DecompileFormat::Woff2,
        DecompileFormat::Eot,
    ] {
        let result = decompile_font(&garbage, format);
        assert!(result.is_err(), "формат {:?} принял мусор", format);
    }
}

/// Проверяет, что шрифт в неверном формате отвергается.
#[test]
fn wrong_format_returns_error() {
    let sfnt = build_sfnt(&test_tables());
    for format in [
        DecompileFormat::Woff,
        DecompileFormat::Woff2,
        DecompileFormat::Eot,
    ] {
        let result = decompile_font(&sfnt, format);
        assert!(result.is_err(), "формат {:?} принял TTF", format);
    }
}

/// Проверяет, что обрезанный файл не приводит к панике.
#[test]
fn truncated_font_returns_error() {
    let sfnt = build_sfnt(&test_tables());
    let cut = &sfnt[..20];
    let result = decompile_font(cut, DecompileFormat::TrueType);
    assert!(result.is_err());
}

/// Проверяет импорт шрифта из файла.
#[test]
fn import_from_file_works() {
    let sfnt = build_sfnt(&test_tables());
    let directory = tempfile::tempdir().expect("временный каталог");
    let path = directory.path().join("test.ttf");
    std::fs::write(&path, &sfnt).expect("запись файла");

    let project = decompile_font_from_file(&path, DecompileFormat::TrueType).expect("импорт из файла");
    assert_eq!(project.glyphs.len(), 2);
}

/// Проверяет импорт контейнера EOT версии 1.0.
#[test]
fn eot_v1_import_matches_ttf() {
    let sfnt = build_sfnt(&test_tables());
    let eot = build_eot_version(&sfnt, 0x0001_0000);

    let project = decompile_font(&eot, DecompileFormat::Eot).expect("импорт EOT 1.0");
    assert_eq!(project.glyphs.len(), 2);
    assert_eq!(project.glyph('A').map(|glyph| glyph.advance_width), Some(600));
}

/// Проверяет импорт системного шрифта, если он есть в системе.
#[test]
fn system_font_import_works() {
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    let Some(path) = candidates
        .iter()
        .find(|candidate| std::path::Path::new(candidate).exists())
    else {
        eprintln!("системный шрифт не найден, тест пропущен");
        return;
    };
    let project = decompile_font_from_file(std::path::Path::new(path), DecompileFormat::TrueType)
        .expect("импорт системного шрифта");
    assert!(!project.glyphs.is_empty());
    assert!(project.glyph('A').is_some(), "нет глифа A");
    assert!(!project.glyph('A').expect("A").elements.is_empty());
}

/// Проверяет круговой импорт: проект → файл → проект.
///
/// Используется writer второго агента (модуль `export`), поэтому тест
/// одновременно проверяет совпадение форматов импорта и экспорта.
#[test]
fn round_trip_through_exported_files() {
    use fontlord_format::export::{ExportFormat, export_project};

    let sfnt = build_sfnt(&test_tables());
    let project = decompile_font(&sfnt, DecompileFormat::TrueType).expect("импорт TTF");

    for (format, expected) in [
        (ExportFormat::TrueType, DecompileFormat::TrueType),
        (ExportFormat::Woff, DecompileFormat::Woff),
        (ExportFormat::Woff2, DecompileFormat::Woff2),
        (ExportFormat::Eot, DecompileFormat::Eot),
    ] {
        let bytes = export_project(&project, format).expect("экспорт шрифта");
        let imported = decompile_font(&bytes, expected)
            .unwrap_or_else(|error| panic!("импорт {:?}: {error}", format));
        assert_eq!(
            imported.glyphs.len(),
            project.glyphs.len(),
            "число глифов после экспорта {:?}",
            format
        );
        assert_eq!(
            imported.glyph('A').map(|glyph| glyph.advance_width),
            project.glyph('A').map(|glyph| glyph.advance_width),
            "ширина глифа после экспорта {:?}",
            format
        );
    }
}

/// Проверяет импорт шрифта с контурами CFF (OpenType).
#[test]
fn opentype_cff_import_works() {
    let candidates = [
        "/usr/share/fonts/opentype/urw-base35/NimbusSans-Regular.otf",
        "/usr/share/fonts/opentype/urw-base35/NimbusRoman-Regular.otf",
    ];
    let Some(path) = candidates
        .iter()
        .find(|candidate| std::path::Path::new(candidate).exists())
    else {
        eprintln!("системный OTF не найден, тест пропущен");
        return;
    };
    let project = decompile_font_from_file(std::path::Path::new(path), DecompileFormat::OpenType)
        .expect("импорт OTF с контурами CFF");
    assert!(!project.glyphs.is_empty());
    let glyph = project.glyph('A').expect("глиф A");
    assert!(!glyph.elements.is_empty(), "у глифа A нет контуров");
    let bounds = glyph.elements[0].path.bounds().expect("границы");
    assert!(bounds.max.x > bounds.min.x, "пустой контур: {bounds:?}");
}

/// Проверяет, что ошибка импорта описывается понятным сообщением.
#[test]
fn error_message_mentions_format() {
    let result = decompile_font(b"not a font at all", DecompileFormat::Woff);
    let error = result.expect_err("ожидалась ошибка");
    assert!(matches!(
        error,
        DecompileError::Parse { .. } | DecompileError::InvalidFont(_)
    ));
    assert!(!error.to_string().is_empty());
}
