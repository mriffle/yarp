#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 ARTIFACT_ROOT" >&2
    exit 64
fi

artifact_root=$1
checksum_list="$artifact_root/checksum-files.txt"
find "$artifact_root" -type f -name '*.sha256' -print | sort >"$checksum_list"

checksum_count=$(wc -l <"$checksum_list" | tr -d ' ')
if [ "$checksum_count" -lt 1 ]; then
    echo "no checksum files found beneath $artifact_root" >&2
    exit 1
fi

while IFS= read -r checksum_file; do
    checksum_dir=$(dirname "$checksum_file")
    checksum_name=$(basename "$checksum_file")
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$checksum_dir" && sha256sum --check "$checksum_name")
    else
        expected=$(awk '{print $1}' "$checksum_file")
        asset_name=$(awk '{print $2}' "$checksum_file")
        actual=$(shasum -a 256 "$checksum_dir/$asset_name" | awk '{print $1}')
        if [ "$actual" != "$expected" ]; then
            echo "checksum mismatch for $checksum_dir/$asset_name" >&2
            exit 1
        fi
    fi
done <"$checksum_list"
