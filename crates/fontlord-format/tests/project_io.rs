//! Интеграционные тесты формата файла проекта (`.flproj`).

use std::fs;
use std::io::{Cursor, Write as _};
use std::path::Path;

use fontlord_core::document::{ElementKind, Glyph, Ligature, Project};
use fontlord_core::tools::shapes::rectangle;
use fontlord_format::project_io::{
    PROJECT_FILE_EXTENSION, PROJECT_FORMAT_VERSION, ProjectIoError, load_project,
    project_from_bytes, project_to_bytes, save_project,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Собирает тестовый проект с глифом, элементом и лигатурой.
fn sample_project() -> Project {
    let mut project = Project {
        name: "Тестовый проект".to_string(),
        units_per_em: 1000,
        ascender: 800,
        descender: -200,
        ..Project::default()
    };

    let mut glyph = Glyph::new('A');
    glyph.name = "glyph_A".to_string();
    glyph.advance_width = 600;
    let path = rectangle(
        fontlord_core::geometry::Point::new(0.0, 0.0),
        fontlord_core::geometry::Point::new(500.0, 700.0),
    );
    let mut next_id = 0;
    let element_id = glyph
        .add_element(ElementKind::Brush, path, &mut next_id)
        .expect("путь не пустой");
    assert_eq!(element_id.0, 1);
    project.glyphs.push(glyph);

    let mut ligature_glyph = Glyph::new('\u{FB01}');
    ligature_glyph.name = "liga_fi".to_string();
    ligature_glyph.advance_width = 900;
    let mut next_id = 0;
    ligature_glyph.add_element(
        ElementKind::Shape,
        rectangle(
            fontlord_core::geometry::Point::new(0.0, 0.0),
            fontlord_core::geometry::Point::new(800.0, 600.0),
        ),
        &mut next_id,
    );
    project.ligatures.push(Ligature {
        name: "liga_fi".to_string(),
        components: vec!['f', 'i'],
        glyph: ligature_glyph,
    });

    project
}

/// Собирает zip-архив с указанными файлами.
fn make_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, content) in entries {
        writer.start_file(*name, options).expect("старт записи");
        writer
            .write_all(content.as_bytes())
            .expect("запись содержимого");
    }
    writer.finish().expect("финализация архива").into_inner()
}

#[test]
fn project_round_trip_through_file() {
    let project = sample_project();
    let dir = tempfile::tempdir().expect("временный каталог");
    let path = dir.path().join(format!("demo.{PROJECT_FILE_EXTENSION}"));

    save_project(&project, &path).expect("сохранение проекта");
    assert!(path.exists(), "файл проекта должен существовать");

    let loaded = load_project(&path).expect("загрузка проекта");
    assert_eq!(loaded, project);
}

#[test]
fn project_round_trip_through_bytes() {
    let project = sample_project();
    let bytes = project_to_bytes(&project).expect("сборка архива");
    assert!(!bytes.is_empty());
    let loaded = project_from_bytes(&bytes).expect("разбор архива");
    assert_eq!(loaded, project);
}

#[test]
fn project_file_extension_is_stable() {
    assert_eq!(PROJECT_FILE_EXTENSION, "flproj");
    assert_eq!(PROJECT_FORMAT_VERSION, 1);
}

#[test]
fn broken_archive_yields_error_without_panic() {
    let dir = tempfile::tempdir().expect("временный каталог");
    let path = dir.path().join("broken.flproj");
    fs::write(&path, "это точно не zip-архив".as_bytes()).expect("запись мусора");

    let result = load_project(&path);
    assert!(result.is_err(), "битый файл должен давать ошибку");
}

#[test]
fn truncated_archive_yields_error_without_panic() {
    let project = sample_project();
    let bytes = project_to_bytes(&project).expect("сборка архива");
    let truncated = &bytes[..bytes.len() / 2];
    assert!(project_from_bytes(truncated).is_err());
}

#[test]
fn unsupported_version_yields_error() {
    let manifest = r#"{
        "version": 99,
        "name": "x",
        "units_per_em": 1000,
        "ascender": 800,
        "descender": -200,
        "settings": { "theme": "System", "language": "English" },
        "glyphs": [],
        "ligatures": []
    }"#;
    let bytes = make_zip(&[("project.json", manifest)]);

    match project_from_bytes(&bytes) {
        Err(ProjectIoError::UnsupportedVersion(version)) => assert_eq!(version, 99),
        other => panic!("ожидалась ошибка UnsupportedVersion, получено {other:?}"),
    }
}

#[test]
fn archive_without_manifest_yields_error() {
    let bytes = make_zip(&[("ligatures.json", r#"{"ligatures":[]}"#)]);

    match project_from_bytes(&bytes) {
        Err(ProjectIoError::Invalid(message)) => {
            assert!(message.contains("project.json"), "сообщение: {message}");
        }
        other => panic!("ожидалась ошибка Invalid, получено {other:?}"),
    }
}

#[test]
fn archive_with_invalid_json_yields_error() {
    let bytes = make_zip(&[("project.json", "{ это не json")]);

    assert!(matches!(
        project_from_bytes(&bytes),
        Err(ProjectIoError::Json(_))
    ));
}

#[test]
fn archive_without_glyph_content_yields_error() {
    let manifest = r#"{
        "version": 1,
        "name": "x",
        "units_per_em": 1000,
        "ascender": 800,
        "descender": -200,
        "settings": { "theme": "System", "language": "English" },
        "glyphs": [{ "codepoint": "A", "name": "glyph_A", "advance_width": 600 }],
        "ligatures": []
    }"#;
    let bytes = make_zip(&[("project.json", manifest)]);

    match project_from_bytes(&bytes) {
        Err(ProjectIoError::Invalid(message)) => {
            assert!(message.contains("glyphs/0041.json"), "сообщение: {message}");
        }
        other => panic!("ожидалась ошибка Invalid, получено {other:?}"),
    }
}

#[test]
fn saving_keeps_previous_file_on_success() {
    let project = sample_project();
    let dir = tempfile::tempdir().expect("временный каталог");
    let path: &Path = &dir.path().join("demo.flproj");

    save_project(&project, path).expect("первое сохранение");
    let first = fs::read(path).expect("чтение файла");

    let mut changed = project.clone();
    changed.name = "Другое имя".to_string();
    save_project(&changed, path).expect("второе сохранение");
    let second = fs::read(path).expect("чтение файла");

    assert_ne!(first, second, "файл должен быть перезаписан");
    let loaded = load_project(path).expect("загрузка проекта");
    assert_eq!(loaded.name, "Другое имя");
}

#[test]
fn empty_project_round_trips() {
    let project = Project::default();
    let bytes = project_to_bytes(&project).expect("сборка архива");
    let loaded = project_from_bytes(&bytes).expect("разбор архива");
    assert_eq!(loaded, project);
    assert!(loaded.glyphs.is_empty());
}
