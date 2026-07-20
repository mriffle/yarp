#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 OUTPUT_PATH" >&2
    exit 64
fi

report_path=$1
binary=${YARP_BINARY:-target/release/yarp}

if [ ! -x "$binary" ]; then
    cargo build --locked --release
fi
if [ ! -x "$binary" ]; then
    echo "YARP release binary is not executable: $binary" >&2
    exit 1
fi

quality_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-scientific-quality.XXXXXX")
trap 'rm -rf "$quality_dir"' EXIT HUP INT TERM

# Combine a boundary-focused synthetic fixture with a reviewed real protein.
# awk writes one normalized LF stream without changing any sequence bytes.
awk '1' \
    tests/fixtures/synthetic/strict-valid.fasta \
    tests/fixtures/reference/uniprot-p62805.fasta \
    >"$quality_dir/quality-input.fasta"

timeout --signal=TERM --kill-after=5 60 "$binary" \
    --fasta-file "$quality_dir/quality-input.fasta" \
    --decoy-method reverse \
    >"$quality_dir/reverse.fasta" \
    2>"$quality_dir/reverse.stderr"

timeout --signal=TERM --kill-after=5 60 "$binary" \
    --fasta-file "$quality_dir/quality-input.fasta" \
    --decoy-method shuffle \
    --seed 1337 \
    --num-shuffles 20 \
    >"$quality_dir/shuffle-first.fasta" \
    2>"$quality_dir/shuffle-first.stderr"
timeout --signal=TERM --kill-after=5 60 "$binary" \
    --fasta-file "$quality_dir/quality-input.fasta" \
    --decoy-method shuffle \
    --seed 1337 \
    --num-shuffles 20 \
    >"$quality_dir/shuffle-second.fasta" \
    2>"$quality_dir/shuffle-second.stderr"
cmp "$quality_dir/shuffle-first.fasta" "$quality_dir/shuffle-second.fasta"

report_parent=$(dirname "$report_path")
mkdir -p "$report_parent"
PYTHONDONTWRITEBYTECODE=1 python3 scripts/scientific_quality_report.py \
    --input "$quality_dir/quality-input.fasta" \
    --reverse "$quality_dir/reverse.fasta" \
    --reverse-diagnostics "$quality_dir/reverse.stderr" \
    --shuffle "$quality_dir/shuffle-first.fasta" \
    --shuffle-diagnostics "$quality_dir/shuffle-first.stderr" \
    --binary "$binary" \
    --output "$report_path"

test -s "$report_path"
