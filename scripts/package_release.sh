#!/bin/sh

set -eu

if [ "$#" -ne 3 ]; then
    echo "usage: $0 BINARY ASSET_NAME OUTPUT_DIRECTORY" >&2
    exit 64
fi

binary=$1
asset_name=$2
output_dir=$3

mkdir -p "$output_dir"
asset_path="$output_dir/$asset_name"
cp "$binary" "$asset_path"
chmod 0755 "$asset_path"

if command -v sha256sum >/dev/null 2>&1; then
    asset_hash=$(sha256sum "$asset_path" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
    asset_hash=$(shasum -a 256 "$asset_path" | awk '{print $1}')
else
    echo "no SHA-256 implementation is available" >&2
    exit 1
fi

echo "$asset_hash  $asset_name" >"$asset_path.sha256"
