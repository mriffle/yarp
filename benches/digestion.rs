use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use yarp::{digest_sequence, Protease};

fn benchmark_digestion(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("tryptic_digestion");
    for length in [100_usize, 1_000, 10_000, 100_000, 1_000_000] {
        let sequence = "AK".repeat(length / 2);
        group.throughput(Throughput::Bytes(length as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(length),
            &sequence,
            |bencher, value| {
                bencher.iter(|| digest_sequence(black_box(value), Protease::Trypsin));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, benchmark_digestion);
criterion_main!(benches);
