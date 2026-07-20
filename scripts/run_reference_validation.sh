#!/bin/sh

set -eu

validation_dir=$(mktemp -d "${TMPDIR:-/tmp}/yarp-reference-validation.XXXXXX")
trap 'rm -rf "$validation_dir"' EXIT HUP INT TERM

PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tools -p 'test_*.py'

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py digest \
    tests/fixtures/synthetic/strict-valid.fasta \
    >"$validation_dir/strict-valid.digest.tsv"
cmp "$validation_dir/strict-valid.digest.tsv" \
    tests/fixtures/reference/strict-valid.digest.expected.tsv

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py report \
    tests/fixtures/synthetic/strict-valid.fasta \
    >"$validation_dir/strict-valid.report.json"
cmp "$validation_dir/strict-valid.report.json" \
    tests/fixtures/reference/strict-valid.report.expected.json

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py digest \
    tests/fixtures/reference/uniprot-p62805.fasta \
    >"$validation_dir/uniprot-p62805.digest.tsv"
cmp "$validation_dir/uniprot-p62805.digest.tsv" \
    tests/fixtures/reference/uniprot-p62805.digest.expected.tsv

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py ions GAK \
    >"$validation_dir/gak.ions.tsv"
cmp "$validation_dir/gak.ions.tsv" \
    tests/fixtures/reference/gak.ions.expected.tsv

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py ions UO \
    >"$validation_dir/uo.ions.tsv"
cmp "$validation_dir/uo.ions.tsv" \
    tests/fixtures/reference/uo.ions.expected.tsv

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py score GAK AGK \
    >"$validation_dir/gak-vs-agk.score.json"
cmp "$validation_dir/gak-vs-agk.score.json" \
    tests/fixtures/reference/gak-vs-agk.score.expected.json

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py permutations RPAK \
    >"$validation_dir/rpak.permutations.json"
cmp "$validation_dir/rpak.permutations.json" \
    tests/fixtures/reference/rpak.permutations.expected.json

PYTHONDONTWRITEBYTECODE=1 python3 tools/reference_oracle.py permutations RPK \
    >"$validation_dir/rpk.permutations.json"
cmp "$validation_dir/rpk.permutations.json" \
    tests/fixtures/reference/rpk.permutations.expected.json
