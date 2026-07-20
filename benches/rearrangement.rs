use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use yarp::{generate_decoy, DecoyMethod, GenerationConfig, Protease};

fn config(method: DecoyMethod, attempts: usize) -> GenerationConfig {
    GenerationConfig {
        decoy_method: method,
        decoy_prefix: "DECOY_".to_owned(),
        seed: 1337,
        protease: Protease::Trypsin,
        num_shuffles: attempts,
    }
}

fn benchmark_rearrangement(criterion: &mut Criterion) {
    let sequence = "MPEPTIDEKPEPTIDERPEPTIDEK";
    let mut group = criterion.benchmark_group("rearrangement");
    group.bench_function("reverse", |bencher| {
        let configuration = config(DecoyMethod::Reverse, 1);
        bencher.iter(|| generate_decoy(black_box(sequence), black_box(&configuration)));
    });
    for attempts in [1_usize, 5, 20] {
        let configuration = config(DecoyMethod::Shuffle, attempts);
        group.bench_with_input(
            BenchmarkId::new("shuffle", attempts),
            &configuration,
            |bencher, value| {
                bencher.iter(|| generate_decoy(black_box(sequence), black_box(value)));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, benchmark_rearrangement);
criterion_main!(benches);
