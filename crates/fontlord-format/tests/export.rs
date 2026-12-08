//! Интеграционные тесты экспорта шрифта.

use fontlord_core::document::{ElementKind, Glyph, Ligature, Project};
use fontlord_core::geometry::{Contour, Path, Point, Segment};
use fontlord_core::tools::shapes;
use fontlord_format::export::curves::{cubic_to_quadratics, quadratic_point};
use fontlord_format::export::{ExportError, ExportFormat, export_project, export_project_to_file};
use read_fonts::types::Tag;
use read_fonts::{FontRef, TableProvider};

/// Строит проект с кругом, прямоугольником, треугольником и лигатурой.
fn sample_project() -> Project {
    let mut project = Project {
        name: "TestFont".to_string(),
        ..Project::default()
    };

    let mut next_id = 0u64;
    let shapes_list = [
        ('C', shapes::circle(Point::new(300.0, 300.0), 200.0)),
        (
            'R',
            shapes::rectangle(Point::new(50.0, 0.0), Point::new(350.0, 700.0)),
        ),
        (
            'T',
            shapes::triangle(
                Point::new(0.0, 0.0),
                Point::new(400.0, 0.0),
                Point::new(200.0, 700.0),
            ),
        ),
    ];

    for (codepoint, path) in shapes_list {
        let mut glyph = Glyph::new(codepoint);
        glyph.name = format!("glyph_{codepoint}");
        glyph.add_element(ElementKind::Shape, path, &mut next_id);
        glyph.update_advance_width(50);
        project.glyphs.push(glyph);
    }

    // Лигатура из двух символов.
    let mut ligature_glyph = Glyph::new('\u{FB00}');
    ligature_glyph.name = "liga_CT".to_string();
    ligature_glyph.add_element(
        ElementKind::Shape,
        shapes::rectangle(Point::new(0.0, 0.0), Point::new(800.0, 700.0)),
        &mut next_id,
    );
    ligature_glyph.update_advance_width(50);
    project.ligatures.push(Ligature {
        name: "CT".to_string(),
        components: vec!['C', 'T'],
        glyph: ligature_glyph,
    });

    project
}

/// Первые четыре байта файла как число.
fn signature(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[test]
fn all_formats_are_exported_with_expected_signatures() {
    let project = sample_project();

    let ttf = export_project(&project, ExportFormat::TrueType).expect("TTF экспортируется");
    assert!(!ttf.is_empty());
    assert_eq!(signature(&ttf), 0x0001_0000);

    let otf = export_project(&project, ExportFormat::OpenType).expect("OTF экспортируется");
    assert!(!otf.is_empty());
    assert_eq!(signature(&otf), 0x4F54_544F);

    let woff = export_project(&project, ExportFormat::Woff).expect("WOFF экспортируется");
    assert!(!woff.is_empty());
    assert_eq!(&woff[0..4], b"wOFF");

    let woff2 = export_project(&project, ExportFormat::Woff2).expect("WOFF2 экспортируется");
    assert!(!woff2.is_empty());
    assert_eq!(&woff2[0..4], b"wOF2");

    let eot = export_project(&project, ExportFormat::Eot).expect("EOT экспортируется");
    assert!(!eot.is_empty());
    // Версия EOT и размер файла в заголовке (little-endian).
    let version = u32::from_le_bytes([eot[8], eot[9], eot[10], eot[11]]);
    assert_eq!(version, 0x0002_0002);
    let size = u32::from_le_bytes([eot[0], eot[1], eot[2], eot[3]]) as usize;
    assert_eq!(size, eot.len());
}

#[test]
fn ttf_is_read_back_by_read_fonts() {
    let project = sample_project();
    let bytes = export_project(&project, ExportFormat::TrueType).expect("TTF экспортируется");
    let font = FontRef::new(&bytes).expect("шрифт читается");

    for tag in [
        b"head", b"cmap", b"glyf", b"loca", b"hhea", b"hmtx", b"maxp", b"name",
    ] {
        assert!(
            font.table_data(Tag::new(tag)).is_some(),
            "в шрифте нет таблицы {}",
            String::from_utf8_lossy(tag)
        );
    }

    // Глифы: .notdef, три обычных глифа и глиф лигатуры.
    let num_glyphs = font.maxp().expect("таблица maxp").num_glyphs();
    assert_eq!(num_glyphs, 5);

    let head = font.head().expect("таблица head");
    assert_eq!(head.units_per_em(), 1000);

    // Раскладка: символы проекта попали в cmap.
    let cmap = font.cmap().expect("таблица cmap");
    for codepoint in ['C', 'R', 'T'] {
        assert!(
            cmap.map_codepoint(codepoint).is_some(),
            "символ {} не найден в cmap",
            codepoint
        );
    }
}

#[test]
fn rectangle_glyph_has_expected_bounds() {
    let project = sample_project();
    let bytes = export_project(&project, ExportFormat::TrueType).expect("TTF экспортируется");
    let font = FontRef::new(&bytes).expect("шрифт читается");

    let gid = font
        .cmap()
        .expect("таблица cmap")
        .map_codepoint('R')
        .expect("глиф прямоугольника есть в cmap");
    let glyf = font.glyf().expect("таблица glyf");
    let loca = font.loca(None).expect("таблица loca");
    let glyph = loca.get(gid, &glyf).expect("глиф читается");
    let outline = glyph.into_glyph().expect("у глифа есть контур");
    let (x_min, y_min, x_max, y_max) = match outline {
        read_fonts::tables::glyf::Glyph::Simple(glyph) => {
            (glyph.x_min(), glyph.y_min(), glyph.x_max(), glyph.y_max())
        }
        read_fonts::tables::glyf::Glyph::Composite(glyph) => {
            (glyph.x_min(), glyph.y_min(), glyph.x_max(), glyph.y_max())
        }
    };

    assert!((x_min as i32 - 50).abs() <= 1, "x_min = {}", x_min);
    assert!((x_max as i32 - 350).abs() <= 1, "x_max = {}", x_max);
    assert!((y_min as i32).abs() <= 1, "y_min = {}", y_min);
    assert!((y_max as i32 - 700).abs() <= 1, "y_max = {}", y_max);
}

#[test]
fn cubic_conversion_keeps_middle_point() {
    let p0 = Point::new(0.0, 0.0);
    let c1 = Point::new(100.0, 200.0);
    let c2 = Point::new(300.0, 200.0);
    let p3 = Point::new(400.0, 0.0);
    let cubic = Segment::Cubic(c1, c2, p3);

    let [(q1, mid), (q2, end)] = cubic_to_quadratics(p0, c1, c2, p3);

    // Середина исходного куба сохраняется: она становится точкой склейки
    // двух квадратичных кривых.
    let cubic_middle = cubic.point_at(p0, 0.5);
    assert!((mid.x - cubic_middle.x).abs() < 1e-3);
    assert!((mid.y - cubic_middle.y).abs() < 1e-3);

    // Каждая половина куба аппроксимируется квадратичной кривой, проходящей
    // через середину этой половины без ошибки.
    let quarter = cubic.point_at(p0, 0.25);
    let quad_middle = quadratic_point(p0, q1, mid, 0.5);
    assert!((quad_middle.x - quarter.x).abs() < 1e-3);
    assert!((quad_middle.y - quarter.y).abs() < 1e-3);

    // Концы совпадают с концами исходного куба.
    assert!((end.x - p3.x).abs() < 1e-3);
    assert!((end.y - p3.y).abs() < 1e-3);
    // Управляющая точка второй кривой лежит внутри контура.
    assert!(q2.x > mid.x && q2.x < p3.x + 1.0);

    // Максимальное отклонение аппроксимации от исходного куба невелико.
    let mut max_error = 0.0f32;
    for step in 0..=100 {
        let t = step as f32 / 100.0;
        let original = cubic.point_at(p0, t);
        let converted = if t <= 0.5 {
            quadratic_point(p0, q1, mid, t * 2.0)
        } else {
            quadratic_point(mid, q2, end, (t - 0.5) * 2.0)
        };
        max_error = max_error.max(original.distance_to(converted));
    }
    // Для кривой размером около 400 единиц ошибка не превышает 0.5%.
    assert!(
        max_error < 2.0,
        "отклонение аппроксимации слишком велико: {}",
        max_error
    );
}

#[test]
fn empty_project_is_reported_as_error() {
    let project = Project::default();
    let error = export_project(&project, ExportFormat::TrueType)
        .expect_err("пустой проект нельзя экспортировать");
    assert!(matches!(error, ExportError::InvalidProject(_)));
}

#[test]
fn broken_coordinates_are_reported_as_error() {
    let mut project = Project::default();
    let mut glyph = Glyph::new('A');
    let mut contour = Contour::new(Point::new(f32::NAN, 0.0));
    contour.segments.push(Segment::Line(Point::new(100.0, 0.0)));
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

    let error = export_project(&project, ExportFormat::TrueType)
        .expect_err("битые координаты нельзя экспортировать");
    assert!(matches!(error, ExportError::InvalidProject(_)));
}

#[test]
fn export_to_file_writes_expected_bytes() {
    let project = sample_project();
    let dir = tempfile::tempdir().expect("временный каталог");
    let path = dir.path().join("font.ttf");
    export_project_to_file(&project, ExportFormat::TrueType, &path).expect("файл записан");

    let written = std::fs::read(&path).expect("файл существует");
    let direct = export_project(&project, ExportFormat::TrueType).expect("TTF экспортируется");
    assert_eq!(written, direct);
}

#[test]
fn export_all_writes_every_format() {
    use fontlord_format::export::export_project_all_to_dir;

    let project = sample_project();
    let dir = tempfile::tempdir().expect("временный каталог");
    let results = export_project_all_to_dir(&project, dir.path());

    assert_eq!(results.len(), 5, "собираются все пять форматов");
    for result in &results {
        assert!(
            result.error.is_none(),
            "ошибка экспорта: {:?}",
            result.error
        );
        let path = result.path.as_ref().expect("путь к файлу");
        assert!(path.exists(), "файл {} не создан", path.display());
        let bytes = std::fs::read(path).expect("файл читается");
        assert!(!bytes.is_empty(), "файл {} пуст", path.display());
    }

    // Имена файлов соответствуют расширениям форматов.
    let mut extensions: Vec<String> = results
        .iter()
        .filter_map(|result| result.path.as_ref())
        .filter_map(|path| {
            path.extension()
                .map(|ext| ext.to_string_lossy().into_owned())
        })
        .collect();
    extensions.sort();
    assert_eq!(extensions, vec!["eot", "otf", "ttf", "woff", "woff2"]);
}

#[test]
fn export_all_reports_error_for_bad_project() {
    use fontlord_format::export::export_project_all_to_dir;

    // Проект без глифов нельзя собрать: ошибка должна быть в результате,
    // а не падением.
    let project = Project::default();
    let dir = tempfile::tempdir().expect("временный каталог");
    let results = export_project_all_to_dir(&project, dir.path());
    assert_eq!(results.len(), 5);
    assert!(
        results.iter().any(|result| result.error.is_some()),
        "ошибка пустого проекта должна быть сообщена"
    );
}
