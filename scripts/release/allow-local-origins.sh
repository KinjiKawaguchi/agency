#!/bin/bash
# Lets the throwaway nodes of snapshot-data.sh place their team at a loopback address: sets
# `federation.allowLocalOrigins` in the config.json of each data directory, when the source tree the nodes were built
# from knows that key (a node refuses an unknown key in its configuration, and one that has the key refuses a team at a
# loopback address without it). usage:
#
#   scripts/release/allow-local-origins.sh <source tree> <data directory>...
set -euo pipefail

source_tree="${1:?usage: $0 <source tree> <data directory>...}"
shift
if ! grep -q 'allow_local_origins' "$source_tree/crates/agency-core/src/federation_config.rs" 2>/dev/null; then
  echo "the source tree has no federation.allowLocalOrigins; the configurations are left as they are"
  exit 0
fi
for directory in "$@"; do
  python3 -I - "$directory/config.json" <<'PYTHON'
import json
import sys

path = sys.argv[1]
with open(path) as file:
    config = json.load(file)
config["federation"] = {**config.get("federation", {}), "allowLocalOrigins": True}
with open(path, "w") as file:
    json.dump(config, file, indent=2)
    file.write("\n")
PYTHON
done
