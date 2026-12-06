//! Бенчмарк разбиения кривых на ломаные: последовательно и параллельно.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};

mod common;

/// Число контуров в каждом пути.
const CONTOUR_COUNTS: [usize; 3] = [10, 100, 1_000];

/// Число шагов аппроксимации кривых.
const STEPS: u32 = 16;

fn bench_flatten(c: &mut Criterion) {
    for count in CONTOUR_COUNTS {
        let path = common::contour_path(count);
        let mut group = c.benchmark_group(format!("flatten/{count}"));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_function("sequential", |b| b.iter(|| path.flatten_sequential(STEPS)));
        group.bench_function("parallel", |b| b.iter(|| path.flatten(STEPS)));
        group.finish();
    }
}

criterion_group!(benches, bench_flatten);
criterion_main!(benches);
