#!/usr/bin/env bash
# Put the state the last nightly run left (mutants_nightly.py) into a folder: its `state.json`, from the newest run of mutation-nightly.yml that
# finished with one. No state is not an error: it is the first night, or the file has expired, and the run then judges the last 24 hours.
#   usage: scripts/ci/mutants-nightly-state.sh OWNER/NAME FOLDER
set -euo pipefail
repo="$1"
folder="$2"
mkdir -p "${folder}"
runs="$(gh run list --repo "${repo}" --workflow mutation-nightly.yml --status success --limit 5 --json databaseId --jq '.[].databaseId')" || runs=''
for run in ${runs}; do
  if gh run download "${run}" --repo "${repo}" --name mutants-nightly-state --dir "${folder}" 2> /dev/null && [ -f "${folder}/state.json" ]; then
    echo "State of run ${run}: $(jq -c '{head, pending: (.pending | length)}' "${folder}/state.json")"
    exit 0
  fi
done
echo 'No state of an earlier run: the first night, or its file has expired.'
