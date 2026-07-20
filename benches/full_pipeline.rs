use std::fmt::Write as _;
use std::io::Cursor;

use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use yarp::{process_fasta, DecoyMethod, GenerationConfig, Protease};

fn benchmark_full_pipeline(criterion: &mut Criterion) {
    let mut input = String::new();
    for index in 0..1_000 {
        writeln!(input, ">protein{index}\nMPEPTIDEKPEPTIDERPEPTIDEK")
            .expect("writing to a String cannot fail");
    }
    let config = GenerationConfig {
        decoy_method: DecoyMethod::Reverse,
        decoy_prefix: "DECOY_".to_owned(),
        seed: 1337,
        protease: Protease::Trypsin,
        num_shuffles: 1,
    };
    let mut group = criterion.benchmark_group("full_pipeline");
    group.throughput(Throughput::Bytes(input.len() as u64));
    group.bench_function("reverse_1000_records", |bencher| {
        bencher.iter(|| {
            let mut reader = Cursor::new(black_box(input.as_bytes()));
            let mut writer = Vec::new();
            process_fasta(black_box(&config), &mut reader, &mut writer)
        });
    });
    group.finish();
}

criterion_group!(benches, benchmark_full_pipeline);
criterion_main!(benches);
