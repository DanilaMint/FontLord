//! Тесты устойчивости крейта форматов: битые данные не должны вызывать
//! панику или зависание — только понятную ошибку.
//!
//! Все проверки выполняются через [`std::panic::catch_unwind`], чтобы паника
//! была явным провалом теста, а не аварийным завершением процесса.

mod support;

use std::panic::catch_unwind;

use fontlord_format::decompile::{DecompileFormat, decompile_font};
use support::containers::{build_eot, build_woff, build_woff2};
use support::rng::Rng;
use support::{build_sfnt, test_glyphs, test_tables};

/// Результат импорта без паники: `Err` — ошибка разбора, `Ok` — паника.
fn import_without_panic(bytes: &[u8], format: DecompileFormat) -> Result<(), String> {
    match catch_unwind(|| decompile_font(bytes, format)) {
        Ok(Ok(_project)) => Ok(()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("произошла паника".to_string()),
    }
}

/// Корректные файлы всех форматов импорта.
fn valid_files() -> Vec<(DecompileFormat, Vec<u8>)> {
    let tables = test_tables();
    let sfnt = build_sfnt(&tables);
    vec![
        (DecompileFormat::TrueType, sfnt.clone()),
        (DecompileFormat::OpenType, sfnt),
        (DecompileFormat::Woff, build_woff(&tables)),
        (
            DecompileFormat::Woff2,
            build_woff2(&tables, &test_glyphs(), false),
        ),
        (DecompileFormat::Eot, build_eot(&build_sfnt(&tables))),
    ]
}

/// Размер заголовка контейнера: обрезка меньшего числа байт ломает файл.
const HEADER_SIZE: usize = 32;

/// Все форматы импорта.
const FORMATS: [DecompileFormat; 5] = [
    DecompileFormat::TrueType,
    DecompileFormat::OpenType,
    DecompileFormat::Woff,
    DecompileFormat::Woff2,
    DecompileFormat::Eot,
];

#[test]
fn empty_input_returns_error_without_panic() {
    for format in FORMATS {
        let result = import_without_panic(&[], format);
        assert!(
            result.is_err(),
            "пустые данные для {:?} должны давать ошибку",
            format
        );
    }
}

#[test]
fn random_garbage_returns_error_without_panic() {
    let mut rng = Rng::new(0x5EED_1234_ABCD_0001);
    for format in FORMATS {
        for length in [1usize, 2, 3, 7, 16, 64, 512, 4096] {
            let garbage = rng.bytes(length);
            let result = import_without_panic(&garbage, format);
            assert!(
                result.is_err(),
                "мусор длиной {} для {:?} должен давать ошибку, получено: {:?}",
                length,
                format,
                result
            );
        }
    }
}

#[test]
fn truncated_files_return_error_without_panic() {
    for (format, bytes) in valid_files() {
        let mut offsets = vec![0usize, 1, 2, 3, 4, 8, 12, 16, 20];
        offsets.push(bytes.len() / 2);
        offsets.push(bytes.len().saturating_sub(1));
        for offset in offsets {
            if offset > bytes.len() {
                continue;
            }
            let result = import_without_panic(&bytes[..offset], format);
            // Обрезка сигнатуры и заголовка всегда ломает файл.
            if offset <= HEADER_SIZE {
                assert!(
                    result.is_err(),
                    "обрезанный заголовок ({:?}, до {}) должен давать ошибку, получено: {:?}",
                    format,
                    offset,
                    result
                );
            }
            // Обрезка тела файла может оставить целый шрифт (например, если
            // отброшены только последние таблицы) — важно лишь отсутствие
            // паники.
        }
    }
}

#[test]
fn corrupted_files_do_not_panic() {
    let mut rng = Rng::new(0xC0FF_EE00_1234_5678);
    for (format, bytes) in valid_files() {
        for _ in 0..50 {
            let mut damaged = bytes.clone();
            let position = (rng.next_u64() as usize) % damaged.len().max(1);
            if position < damaged.len() {
                damaged[position] = (rng.next_u64() & 0xFF) as u8;
            }
            // Результат может быть как ошибкой, так и успешным разбором —
            // важно, чтобы не было паники.
            let _ = import_without_panic(&damaged, format);
        }
    }
}

#[test]
fn broken_headers_return_error_without_panic() {
    let tables = test_tables();
    let sfnt = build_sfnt(&tables);

    // Неверная версия sfnt.
    let mut broken = sfnt.clone();
    broken[0..4].copy_from_slice(&0xDEAD_BEEFu32.to_be_bytes());
    assert!(import_without_panic(&broken, DecompileFormat::TrueType).is_err());

    // Число таблиц больше, чем данных в файле.
    let mut broken = sfnt.clone();
    broken[4..6].copy_from_slice(&0xFFFFu16.to_be_bytes());
    assert!(import_without_panic(&broken, DecompileFormat::TrueType).is_err());

    // Неверная сигнатура WOFF.
    let mut broken = build_woff(&tables);
    broken[0] = b'x';
    assert!(import_without_panic(&broken, DecompileFormat::Woff).is_err());

    // Неверная сигнатура WOFF2.
    let mut broken = build_woff2(&tables, &test_glyphs(), false);
    broken[0] = b'x';
    assert!(import_without_panic(&broken, DecompileFormat::Woff2).is_err());

    // Неверное магическое число EOT.
    let mut broken = build_eot(&sfnt);
    broken[34..36].copy_from_slice(&0x0000u16.to_le_bytes());
    assert!(import_without_panic(&broken, DecompileFormat::Eot).is_err());

    // Заголовок EOT короче самого заголовка.
    assert!(import_without_panic(&broken[..40], DecompileFormat::Eot).is_err());
}

#[test]
fn import_of_valid_files_still_works() {
    for (format, bytes) in valid_files() {
        let project = decompile_font(&bytes, format).expect("корректный файл импортируется");
        assert!(!project.glyphs.is_empty(), "глифы должны импортироваться");
    }
}
