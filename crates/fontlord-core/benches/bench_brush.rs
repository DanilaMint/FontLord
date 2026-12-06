//! Бенчмарк построения контура кисти: последовательно и параллельно.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use fontlord_core::tools::brush::{stroke_outline, stroke_outline_sequential};

mod common;

/// Число точек росчерка в каждом наборе.
const POINT_COUNTS: [usize; 3] = [100, 1_000, 10_000];

fn bench_brush(c: &mut Criterion) {
    for count in POINT_COUNTS {
        let points = common::stroke_points(count);
        let mut group = c.benchmark_group(format!("brush/{count}"));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_function("sequential", |b| {
            b.iter(|| stroke_outline_sequential(&points, 24.0))
        });
        group.bench_function("parallel", |b| b.iter(|| stroke_outline(&points, 24.0)));
        group.finish();
    }
}

criterion_group!(benches, bench_brush);
criterion_main!(benches);
