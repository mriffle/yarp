# YARP — Yet Another Rearranger of Peptides

YARP is a Rust command-line program for deterministic, protease-aware
target-decoy FASTA generation. It supports constrained pseudo-reverse and
seeded pseudo-shuffle decoys while preserving each zero-missed-cleavage tryptic
segment's length, residue composition, and cleavage boundaries.

The normative input, scoring, collision, and reproducibility contracts are in
[`docs/behavior-spec.md`](docs/behavior-spec.md).

## Install or build

Download a staged binary from the GitHub releases page, or build the committed
dependency graph with Rust 1.79:

```sh
cargo build --locked --release
```

## Run

Generate reverse decoys and redirect FASTA-only stdout:

```sh
yarp --fasta-file proteins.fasta > proteins-with-decoys.fasta
```

Generate deterministic shuffle decoys using 20 candidates per peptide:

```sh
yarp --fasta-file proteins.fasta \
  --decoy-method shuffle \
  --num-shuffles 20 \
  --seed 1337 > proteins-with-decoys.fasta
```

Diagnostics and collision counts go to stderr. Persistent logging is disabled
unless an explicit writable path is requested:

```sh
yarp --fasta-file proteins.fasta --log-file yarp.log > output.fasta
```

Run the container as the current non-root user with read-only input:

```sh
docker run --rm --user "$(id -u):$(id -g)" \
  --mount type=bind,src="$PWD",dst=/data,readonly \
  mriffle/yarp:latest --fasta-file /data/proteins.fasta > output.fasta
```

The image entrypoint invokes `yarp`; an additional `yarp` command is not
required.

## Input contract

- Input must be valid UTF-8 FASTA with unique, nonempty headers and sequences.
- Accepted residues are uppercase canonical amino acids plus `U` and `O`.
- Lowercase residues, ambiguity codes `B/J/X/Z`, whitespace, comments, and
  malformed records fail explicitly.
- One terminal `*` is accepted and removed; internal or repeated stops fail.
- An input header already beginning with the selected decoy prefix is rejected.

YARP writes each normalized target followed by its decoy. Check the process
exit status before using redirected output: streaming I/O failures can leave a
partial file.

## Development verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings -W clippy::pedantic
cargo test --locked --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
```

Extended property, oracle, fuzz, mutation, coverage, benchmark, and release
checks are documented in [`docs/testing.md`](docs/testing.md).
