//! Бенчмарк площади и границ пути: последовательно и параллельно.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

mod common;

/// Число контуров в каждом пути.
const CONTOUR_COUNTS: [usize; 3] = [10, 100, 1_000];

/// Число шагов аппроксимации кривых при вычислении площади.
const STEPS: u32 = 16;

fn bench_area(c: &mut Criterion) {
    for count in CONTOUR_COUNTS {
        let path = common::contour_path(count);
        let mut group = c.benchmark_group(format!("area/{count}"));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_function("signed_area_sequential", |b| {
            b.iter(|| path.signed_area_sequential(STEPS))
        });
        group.bench_function("signed_area_parallel", |b| {
            b.iter(|| path.signed_area(STEPS))
        });
        group.bench_function("bounds_sequential", |b| b.iter(|| path.bounds_sequential()));
        group.bench_function("bounds_parallel", |b| b.iter(|| path.bounds()));
        group.finish();
    }
}

criterion_group!(benches, bench_area);
criterion_main!(benches);
