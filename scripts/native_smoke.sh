#!/bin/sh

set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 BINARY SEEDED_OUTPUT" >&2
    exit 64
fi

binary=$1
seeded_output=$2

case "$binary" in
    /* | [A-Za-z]:/*) ;;
    *) binary="$(pwd)/$binary" ;;
esac

if [ ! -x "$binary" ]; then
    echo "YARP binary is not executable: $binary" >&2
    exit 1
fi

smoke_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-native-smoke.XXXXXX")
trap 'rm -rf "$smoke_dir"' EXIT HUP INT TERM

run_timed() {
    "$@" &
    command_pid=$!
    timeout_marker="$smoke_dir/timeout-$command_pid"
    (
        sleep 30
        if kill -TERM "$command_pid" 2>/dev/null; then
            : >"$timeout_marker"
            sleep 2
            kill -KILL "$command_pid" 2>/dev/null || true
        fi
    ) &
    watchdog_pid=$!

    if wait "$command_pid"; then
        command_status=0
    else
        command_status=$?
    fi
    kill -TERM "$watchdog_pid" 2>/dev/null || true
    wait "$watchdog_pid" 2>/dev/null || true
    if [ -f "$timeout_marker" ]; then
        echo "command timed out after 30 seconds: $*" >&2
        return 124
    fi
    return "$command_status"
}

input_dir="$smoke_dir/input with spaces-unicode-µ"
mkdir -p "$input_dir"
input_fasta="$input_dir/reference input.fasta"

{
    echo ">sp|P00001|FIRST_PROTEIN"
    echo "MKWVTFISLLFLFSSAYSRGVFRRDTHKSEIAHRFKDLGE"
    echo ">sp|P00002|SECOND_PROTEIN"
    echo "GASQAGAPQGRVAAAPAPAPAK"
} > "$input_fasta"

if run_timed "$binary" >"$smoke_dir/no-args.stdout" 2>"$smoke_dir/no-args.stderr"; then
    echo "YARP unexpectedly succeeded without required arguments" >&2
    exit 1
else
    no_args_status=$?
    if [ "$no_args_status" -eq 124 ]; then
        echo "YARP no-argument smoke test timed out" >&2
        exit 1
    fi
fi

run_timed "$binary" --help >"$smoke_dir/help.stdout" 2>"$smoke_dir/help.stderr"
run_timed "$binary" --version >"$smoke_dir/version.stdout" 2>"$smoke_dir/version.stderr"
grep -q "fasta-file" "$smoke_dir/help.stdout"
grep -Eq '[0-9]+\.[0-9]+\.[0-9]+' "$smoke_dir/version.stdout"

if run_timed "$binary" --fasta-file "$input_dir/does-not-exist.fasta" \
    >"$smoke_dir/missing.stdout" 2>"$smoke_dir/missing.stderr"; then
    echo "YARP unexpectedly accepted a missing input path" >&2
    exit 1
else
    missing_status=$?
    if [ "$missing_status" -eq 124 ]; then
        echo "YARP missing-input smoke test timed out" >&2
        exit 1
    fi
fi

crlf_fasta="$input_dir/reference crlf.fasta"
awk '{ printf "%s\r\n", $0 }' "$input_fasta" >"$crlf_fasta"
run_timed "$binary" --fasta-file "$input_fasta" --decoy-method reverse \
    >"$smoke_dir/lf-output.fasta" 2>"$smoke_dir/lf.stderr"
run_timed "$binary" --fasta-file "$crlf_fasta" --decoy-method reverse \
    >"$smoke_dir/crlf-output.fasta" 2>"$smoke_dir/crlf.stderr"
cmp "$smoke_dir/lf-output.fasta" "$smoke_dir/crlf-output.fasta"

first_output="$smoke_dir/seeded-first.fasta"
second_output="$smoke_dir/seeded-second.fasta"
run_timed "$binary" \
    --fasta-file "$input_fasta" \
    --decoy-method shuffle \
    --seed 1337 \
    --num-shuffles 20 \
    >"$first_output" 2>"$smoke_dir/seeded-first.stderr"
run_timed "$binary" \
    --fasta-file "$input_fasta" \
    --decoy-method shuffle \
    --seed 1337 \
    --num-shuffles 20 \
    >"$second_output" 2>"$smoke_dir/seeded-second.stderr"

cmp "$first_output" "$second_output"

header_count=$(grep -c '^>' "$first_output")
if [ "$header_count" -ne 4 ]; then
    echo "expected four FASTA records, found $header_count" >&2
    exit 1
fi

if grep -q "$(printf '\r')" "$first_output"; then
    echo "generated FASTA contains carriage returns" >&2
    exit 1
fi

awk '
    /^>/ { headers += 1; next }
    NF == 0 { exit 1 }
    { sequences += 1 }
    END { if (headers != 4 || sequences != 4) exit 1 }
' "$first_output"

seeded_parent=$(dirname "$seeded_output")
mkdir -p "$seeded_parent"
cp "$first_output" "$seeded_output"
