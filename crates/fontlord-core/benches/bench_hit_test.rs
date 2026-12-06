//! Бенчмарк попадания по элементам глифа: последовательно и параллельно.

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use fontlord_core::geometry::Point;
use fontlord_core::tools::hittest::{elements_at, elements_at_indices, hit_test_element};

mod common;

/// Число элементов глифа в каждом наборе.
const ELEMENT_COUNTS: [usize; 3] = [10, 100, 1_000];

/// Точка проверки попадания.
const PROBE: Point = Point::new(5.0, 5.0);

/// Допуск попадания.
const TOLERANCE: f32 = 1.0;

fn bench_hit_test(c: &mut Criterion) {
    for count in ELEMENT_COUNTS {
        let elements = common::elements(count);
        let mut group = c.benchmark_group(format!("hit_test/{count}"));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_function("sequential", |b| {
            b.iter(|| {
                elements
                    .iter()
                    .filter(|element| hit_test_element(element, PROBE, TOLERANCE))
                    .count()
            })
        });
        group.bench_function("parallel", |b| {
            b.iter(|| elements_at(&elements, PROBE, TOLERANCE).len())
        });
        group.bench_function("parallel_indices", |b| {
            b.iter(|| elements_at_indices(&elements, PROBE, TOLERANCE).len())
        });
        group.finish();
    }
}

criterion_group!(benches, bench_hit_test);
criterion_main!(benches);
