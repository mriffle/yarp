#!/bin/sh

set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 OUTPUT_ROOT" >&2
    exit 64
fi

output_root=$1
file_list="$output_root/seeded-files.txt"
find "$output_root" -type f -name seeded-output.fasta -print | sort >"$file_list"

file_count=$(wc -l <"$file_list" | tr -d ' ')
if [ "$file_count" -lt 2 ]; then
    echo "expected at least two cross-platform seeded outputs, found $file_count" >&2
    exit 1
fi

reference=$(sed -n '1p' "$file_list")
while IFS= read -r candidate; do
    cmp "$reference" "$candidate"
done <"$file_list"
