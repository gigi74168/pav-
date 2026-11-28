use criterion::{Criterion, criterion_group, criterion_main};
use pave_data::carte::CarteSource;
use std::hint::black_box;

fn generation(c: &mut Criterion) {
    let carte = CarteSource::depuis_ron(include_str!("../../../data/carte.ron"))
        .unwrap()
        .compiler()
        .unwrap();
    c.bench_function("ville_generation", |b| {
        b.iter(|| black_box(pave_ville::Ville::generer(&carte)))
    });
}

criterion_group! {
    name = benches;
    config = Criterion::default().sample_size(10);
    targets = generation
}
criterion_main!(benches);
