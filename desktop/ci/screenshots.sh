#!/usr/bin/env bash
set -euo pipefail
mkdir -p artifacts
python ci/startup_captures.py
python ci/ended_captures.py
python ci/waiting_captures.py
python ci/inbox_captures.py
