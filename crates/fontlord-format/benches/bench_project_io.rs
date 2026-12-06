//! Бенчмарк сохранения и загрузки проекта (архив `.flproj`).
//!
//! Измеряется полный цикл работы с архивом: упаковка проекта в zip и
//! распаковка с чтением содержимого.

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use fontlord_format::project_io::{project_from_bytes, project_to_bytes};

mod common;

/// Число глифов в тестовом проекте.
const GLYPH_COUNT: usize = 500;

fn bench_project_io(criterion: &mut Criterion) {
    let project = common::project(GLYPH_COUNT);
    let bytes = project_to_bytes(&project).expect("проект сохранён в байты");

    let mut group = criterion.benchmark_group("project_io");
    group.throughput(Throughput::Bytes(bytes.len() as u64));
    group.bench_function("to_bytes", |bencher| {
        bencher.iter(|| project_to_bytes(&project).expect("проект сохранён в байты"))
    });
    group.bench_function("from_bytes", |bencher| {
        bencher.iter_batched(
            || bytes.clone(),
            |data| project_from_bytes(&data).expect("проект загружен из байтов"),
            BatchSize::SmallInput,
        )
    });
    group.finish();
}

criterion_group!(benches, bench_project_io);
criterion_main!(benches);
