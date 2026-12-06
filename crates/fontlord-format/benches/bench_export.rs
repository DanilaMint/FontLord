//! Бенчмарк экспорта проекта в шрифтовые форматы.
//!
//! Измеряется полный цикл экспорта: построение плана, сборка таблиц и
//! запись файла. Для каждого объёма сравниваются последовательный и
//! параллельный режимы сборки.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use fontlord_format::export::{BuildMode, ExportFormat, export_project_with_mode};

mod common;

/// Числа глифов в тестовых проектах.
const GLYPH_COUNTS: [usize; 2] = [100, 1_000];

fn bench_export(criterion: &mut Criterion) {
    for glyph_count in GLYPH_COUNTS {
        let project = common::project(glyph_count);
        let mut group = criterion.benchmark_group(format!("export_{glyph_count}"));
        group.throughput(Throughput::Elements(glyph_count as u64));

        group.bench_function("ttf_sequential", |bencher| {
            bencher.iter(|| {
                export_project_with_mode(&project, ExportFormat::TrueType, BuildMode::Sequential)
            });
        });
        group.bench_function("ttf_parallel", |bencher| {
            bencher.iter(|| {
                export_project_with_mode(&project, ExportFormat::TrueType, BuildMode::Parallel)
            });
        });
        group.bench_function("woff2_sequential", |bencher| {
            bencher.iter(|| {
                export_project_with_mode(&project, ExportFormat::Woff2, BuildMode::Sequential)
            });
        });
        group.bench_function("woff2_parallel", |bencher| {
            bencher.iter(|| {
                export_project_with_mode(&project, ExportFormat::Woff2, BuildMode::Parallel)
            });
        });
        group.finish();
    }
}

criterion_group!(benches, bench_export);
criterion_main!(benches);
