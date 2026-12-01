#!/usr/bin/env bash
# Starts the built app once with --smoke, as the release builds do with the packaged one: it must show a frame and
# exit 0 before its own 30-second deadline. Linux runs it under a virtual display with Mesa's software Vulkan; Windows
# on the runner's desktop, where Direct3D falls back to its software adapter when there is no GPU.
#
#   ci/smoke.sh [debug|release]
set -euo pipefail
profile="${1:-debug}"
exe="$CARGO_TARGET_DIR/$profile/agency-desktop"
if [[ "${OS:-}" == Windows_NT ]]; then
  "$exe.exe" --smoke
else
  dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' timeout 60 "$exe" --smoke
fi
echo "agency-desktop --smoke showed a frame and exited 0"
