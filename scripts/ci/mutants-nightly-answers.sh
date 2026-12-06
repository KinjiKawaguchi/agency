#!/usr/bin/env bash
# What a shard of the nightly run answered, copied where the report reads it: the outcomes and the list of the mutants of the pass that decides
# (the merged ones when a second pass ran, else the first pass's). Nothing is copied when the shard wrote none.
#   usage: scripts/ci/mutants-nightly-answers.sh WORK FOLDER
set -euo pipefail
work="$1"
folder="$2"
for kept in "${work}/mutants.out.merged" "${work}/mutants.out"; do
  if [ -f "${kept}/outcomes.json" ] && [ -f "${kept}/mutants.json" ]; then
    mkdir -p "${folder}"
    cp "${kept}/outcomes.json" "${kept}/mutants.json" "${folder}/"
    exit 0
  fi
done
echo "No outcomes in ${work}."
