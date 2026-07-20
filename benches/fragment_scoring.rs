use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use yarp::{fragment_ions, shared_fragment_score};

fn benchmark_fragment_scoring(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("fragment_scoring");
    for length in [8_usize, 16, 32, 64] {
        let peptide = "PEPTIDEA".repeat(length.div_ceil(8));
        let peptide = &peptide[..length];
        group.bench_with_input(
            BenchmarkId::new("ions", length),
            &peptide,
            |bencher, value| {
                bencher.iter(|| fragment_ions(black_box(value)));
            },
        );
        let reversed: String = peptide.chars().rev().collect();
        group.bench_with_input(
            BenchmarkId::new("score", length),
            &(peptide, reversed),
            |bencher, (left, right)| {
                bencher.iter(|| shared_fragment_score(black_box(left), black_box(right)));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, benchmark_fragment_scoring);
criterion_main!(benches);
