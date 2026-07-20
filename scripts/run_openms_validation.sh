#!/bin/sh

set -eu

# OpenMS 3.4.1 is pinned by OCI digest so scheduled and release validation do
# not silently change when a registry tag is moved.
openms_image='ghcr.io/openms/openms-executables:3.4.1@sha256:9ae518d8877de5943309950db8eeba56064fd3720743bd6b3f670bb886412e71'
repository=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
validation_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-openms-validation.XXXXXX")
trap 'rm -rf "$validation_dir"' EXIT HUP INT TERM

docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$repository:/work:ro" \
    --volume "$validation_dir:/output" \
    --workdir /work \
    "$openms_image" \
    Digestor \
    -in tests/fixtures/reference/uniprot-p62805.fasta \
    -out /output/uniprot-p62805.openms.fasta \
    -out_type fasta \
    -enzyme Trypsin \
    -missed_cleavages 0 \
    -min_length 1 \
    -max_length 0 \
    -FASTA:ID both \
    -FASTA:description remove \
    -threads 1 \
    -no_progress

PYTHONDONTWRITEBYTECODE=1 python3 tools/compare_openms_digest.py \
    "$validation_dir/uniprot-p62805.openms.fasta" \
    tests/fixtures/reference/uniprot-p62805.digest.expected.tsv
