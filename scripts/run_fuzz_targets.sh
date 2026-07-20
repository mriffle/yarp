#!/bin/sh

set -eu

duration=${1:-60}
fuzz_toolchain=${FUZZ_TOOLCHAIN:-nightly-2026-07-15}
targets=$(cargo +"$fuzz_toolchain" fuzz list)
fuzz_work_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-fuzz-corpus.XXXXXX")
trap 'rm -rf "$fuzz_work_dir"' EXIT HUP INT TERM

if [ -z "$targets" ]; then
    echo "cargo fuzz did not discover any fuzz targets" >&2
    exit 1
fi

for target in $targets; do
    target_corpus="$fuzz_work_dir/$target"
    mkdir -p "$target_corpus"
    if [ -d "fuzz/corpus/$target" ]; then
        cp -R "fuzz/corpus/$target/." "$target_corpus/"
    fi
    cargo +"$fuzz_toolchain" fuzz run "$target" "$target_corpus" -- \
        -max_total_time="$duration" \
        -timeout=10 \
        -rss_limit_mb=2048
done
