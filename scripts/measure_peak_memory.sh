#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 OUTPUT_TSV" >&2
    exit 64
fi

output_path=$1
binary=${YARP_BINARY:-target/release/yarp}
LC_ALL=C
export LC_ALL

if [ ! -x /usr/bin/time ]; then
    echo "GNU /usr/bin/time is required for peak-memory measurement" >&2
    exit 1
fi
if ! /usr/bin/time --version 2>&1 | grep -q "GNU Time"; then
    echo "/usr/bin/time is not GNU time" >&2
    exit 1
fi
if [ ! -x "$binary" ]; then
    cargo build --locked --release
fi
if [ ! -x "$binary" ]; then
    echo "YARP release binary is not executable: $binary" >&2
    exit 1
fi

measurement_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-peak-memory.XXXXXX")
trap 'rm -rf "$measurement_dir"' EXIT HUP INT TERM
temporary_report="$measurement_dir/peak-memory.tsv"
printf 'records\tmethod\tpeak_rss_kib\telapsed_seconds\n' >"$temporary_report"

measure() {
    record_count=$1
    method=$2
    input_path="$measurement_dir/input-$record_count.fasta"
    timing_path="$measurement_dir/time-$record_count-$method.tsv"
    diagnostics_path="$measurement_dir/diagnostics-$record_count-$method.txt"

    if [ ! -f "$input_path" ]; then
        awk -v records="$record_count" 'BEGIN {
            for (record = 1; record <= records; record += 1) {
                printf ">memory_%06d\nPEPTIDERPEPTIDEK\n", record
            }
        }' >"$input_path"
    fi

    set -- \
        --fasta-file "$input_path" \
        --decoy-method "$method"
    if [ "$method" = "shuffle" ]; then
        set -- "$@" --seed 1337 --num-shuffles 20
    fi

    /usr/bin/time \
        --format '%M\t%e' \
        --output "$timing_path" \
        "$binary" "$@" \
        >/dev/null 2>"$diagnostics_path"

    IFS="$(printf '\t')" read -r peak_rss elapsed_seconds <"$timing_path"
    case "$peak_rss" in
        '' | *[!0-9]*)
            echo "invalid GNU time output for $record_count/$method" >&2
            exit 1
            ;;
    esac
    case "$elapsed_seconds" in
        '' | *[!0-9.]* | *.*.*)
            echo "invalid GNU time output for $record_count/$method" >&2
            exit 1
            ;;
    esac
    printf '%s\t%s\t%s\t%s\n' \
        "$record_count" "$method" "$peak_rss" "$elapsed_seconds" \
        >>"$temporary_report"
}

measure 1000 reverse
measure 1000 shuffle
measure 10000 reverse
measure 10000 shuffle

output_parent=$(dirname "$output_path")
mkdir -p "$output_parent"
cp "$temporary_report" "$output_path"
