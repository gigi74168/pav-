use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn tick_foule(c: &mut Criterion) {
    let mut g = c.benchmark_group("sim_tick");
    for &n in &[2_000u32, 5_000, 10_000] {
        let mut w = pave_bench::monde_chaud(n, 1, 200);
        g.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                w.step();
                black_box(w.tick());
            })
        });
    }
    g.finish();
}

criterion_group!(benches, tick_foule);
criterion_main!(benches);
