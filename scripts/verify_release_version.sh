#!/bin/sh

set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "usage: $0 RELEASE_TAG [BINARY]" >&2
    exit 64
fi

release_tag=$1
binary=${2:-}

package_version=$(awk '
    /^\[package\][[:space:]]*$/ { in_package = 1; next }
    /^\[/ { in_package = 0 }
    in_package && /^[[:space:]]*version[[:space:]]*=/ {
        value = $0
        sub(/^[^=]*=[[:space:]]*"/, "", value)
        sub(/"[[:space:]]*$/, "", value)
        print value
        exit
    }
' Cargo.toml)

if [ -z "$package_version" ]; then
    echo "could not read [package].version from Cargo.toml" >&2
    exit 1
fi

expected_tag="v$package_version"
if [ "$release_tag" != "$expected_tag" ]; then
    echo "release tag $release_tag does not match Cargo package version $package_version" >&2
    exit 1
fi

if [ -n "$binary" ]; then
    reported_version=$("$binary" --version)
    case "$reported_version" in
        *"$package_version"*) ;;
        *)
            echo "binary version '$reported_version' does not contain $package_version" >&2
            exit 1
            ;;
    esac
fi

echo "$package_version"
