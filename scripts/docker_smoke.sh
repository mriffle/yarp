#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "usage: $0 IMAGE [NATIVE_BINARY]" >&2
    exit 64
fi

image=$1
native_binary=${2:-}
smoke_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-docker-smoke.XXXXXX")
trap 'chmod -R u+rwX "$smoke_dir" 2>/dev/null || true; rm -rf "$smoke_dir"' EXIT HUP INT TERM

input_dir="$smoke_dir/read only input"
output_dir="$smoke_dir/output"
mkdir -p "$input_dir" "$output_dir"
input_fasta="$input_dir/reference.fasta"

{
    echo ">sp|P00001|CONTAINER_SMOKE"
    echo "MKWVTFISLLFLFSSAYSRGVFRRDTHKSEIAHRFKDLGE"
} > "$input_fasta"

chmod 0444 "$input_fasta"
chmod 0555 "$input_dir"
chmod 0777 "$output_dir"

container_uid=$(timeout --signal=TERM --kill-after=5 30 \
    docker run --rm --read-only --entrypoint /usr/bin/id "$image" -u)
if [ "$container_uid" -eq 0 ]; then
    echo "container runs as root by default" >&2
    exit 1
fi

if timeout --signal=TERM --kill-after=5 30 \
    docker run --rm --read-only "$image" \
    >"$output_dir/no-args.stdout" 2>"$output_dir/no-args.stderr"; then
    echo "container unexpectedly succeeded without required arguments" >&2
    exit 1
else
    no_args_status=$?
    if [ "$no_args_status" -eq 124 ] || [ "$no_args_status" -eq 137 ]; then
        echo "container no-argument smoke test timed out" >&2
        exit 1
    fi
fi

timeout --signal=TERM --kill-after=5 30 \
    docker run --rm --read-only "$image" --help \
    >"$output_dir/help.stdout" 2>"$output_dir/help.stderr"
timeout --signal=TERM --kill-after=5 30 \
    docker run --rm --read-only "$image" yarp --version \
    >"$output_dir/version.stdout" 2>"$output_dir/version.stderr"
grep -q "fasta-file" "$output_dir/help.stdout"

container_output="$output_dir/container.fasta"
timeout --signal=TERM --kill-after=5 30 \
    docker run --rm --read-only \
    --tmpfs /tmp:rw,noexec,nosuid,size=16m \
    --mount "type=bind,src=$input_fasta,dst=/data/reference.fasta,readonly" \
    --mount "type=bind,src=$output_dir,dst=/output" \
    --entrypoint /bin/sh \
    "$image" \
    -c 'exec /usr/local/bin/entrypoint.sh \
        --fasta-file /data/reference.fasta \
        --decoy-method shuffle \
        --seed 1337 \
        --num-shuffles 20 \
        > /output/container.fasta' \
    2>"$output_dir/container.stderr"

if [ "$(grep -c '^>' "$container_output")" -ne 2 ]; then
    echo "container output does not contain one target and one decoy" >&2
    exit 1
fi

if [ -n "$native_binary" ]; then
    timeout --signal=TERM --kill-after=5 30 \
        "$native_binary" --version >"$output_dir/native-version.stdout"
    cmp "$output_dir/native-version.stdout" "$output_dir/version.stdout"

    native_output="$output_dir/native.fasta"
    timeout --signal=TERM --kill-after=5 30 "$native_binary" \
        --fasta-file "$input_fasta" \
        --decoy-method shuffle \
        --seed 1337 \
        --num-shuffles 20 \
        >"$native_output" 2>"$output_dir/native.stderr"
    cmp "$native_output" "$container_output"
fi
