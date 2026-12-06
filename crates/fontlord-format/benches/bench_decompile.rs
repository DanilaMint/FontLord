//! Бенчмарк декомпиляции готового шрифта в проект.
//!
//! Шрифт готовится один раз (экспортом тестового проекта), а в цикле
//! измеряется только импорт: разбор контуров и перевод квадратичных кривых
//! в кубические. Сравниваются последовательный и параллельный режимы.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use fontlord_format::decompile::{DecompileFormat, ImportMode, decompile_font_with_mode};
use fontlord_format::export::{ExportFormat, export_project};

mod common;

/// Числа глифов в тестовых шрифтах.
const GLYPH_COUNTS: [usize; 2] = [500, 3_000];

fn bench_decompile(criterion: &mut Criterion) {
    for glyph_count in GLYPH_COUNTS {
        let project = common::project(glyph_count);
        let bytes = export_project(&project, ExportFormat::TrueType).expect("экспорт в TTF выполнен");

        let mut group = criterion.benchmark_group(format!("decompile_{glyph_count}"));
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_function("sequential", |bencher| {
            bencher.iter(|| {
                decompile_font_with_mode(
                    &bytes,
                    DecompileFormat::TrueType,
                    ImportMode::Sequential,
                )
            });
        });
        group.bench_function("parallel", |bencher| {
            bencher.iter(|| {
                decompile_font_with_mode(&bytes, DecompileFormat::TrueType, ImportMode::Parallel)
            });
        });
        group.finish();
    }
}

criterion_group!(benches, bench_decompile);
criterion_main!(benches);
