#!/usr/bin/env bash
# Runs the steps of a Swift job on Linux in the pinned Swift image, which it takes from whichever registry gives it (agency#5401). A job with `container:`
# pulls its image before its first step and from one registry, with nothing to fall back to, and an anonymous pull shares a registry's limit with strangers.
#
#   swift-container.sh start        pulls $SWIFT_IMAGE (name:tag@digest), else the same digest from Docker Hub; starts the container and puts
#                                   `swift-shell` on the job's PATH
#   swift-container.sh run <file>   runs a step's script in the container: what `swift-shell <file>`, the `shell:` of such a step, calls
#
# The workspace and the runner's temporary folder are at the same paths in the container as outside, so the files GitHub names in the environment
# ($GITHUB_OUTPUT, $GITHUB_ENV, the step's script) are the same files.
set -euo pipefail

CONTAINER=swift-ci
FALLBACK=docker.io/library/swift
TRIES=3

say() { printf 'swift-container: %s\n' "$*"; }

pull_image() { # name digest: prints the reference that was pulled
  local source try
  for source in "$1@$2" "$FALLBACK@$2"; do
    for ((try = 1; try <= TRIES; try++)); do
      if docker pull --quiet "$source" >&2; then
        printf '%s' "$source"
        return 0
      fi
      say "$source: try $try of $TRIES failed" >&2
      if ((try < TRIES)); then sleep $((try * 10)); fi
    done
  done
  return 1
}

start() {
  local tagged digest image shims
  tagged=${SWIFT_IMAGE%@*}
  digest=${SWIFT_IMAGE##*@}
  if ! image=$(pull_image "${tagged%:*}" "$digest"); then
    echo "::error::registry refused: neither ${tagged%:*} nor $FALLBACK gave the Swift image $digest. The registries failed, not the build: run the job again."
    exit 1
  fi
  docker run --detach --name "$CONTAINER" --volume "$GITHUB_WORKSPACE:$GITHUB_WORKSPACE" --volume "$RUNNER_TEMP:$RUNNER_TEMP" "$image" tail -f /dev/null
  shims=$RUNNER_TEMP/swift-shell
  mkdir -p "$shims"
  cat > "$shims/swift-shell" <<SHIM
#!/usr/bin/env bash
exec bash "$GITHUB_WORKSPACE/apple/scripts/swift-container.sh" run "\$1"
SHIM
  chmod +x "$shims/swift-shell"
  printf '%s\n' "$shims" >> "$GITHUB_PATH"
  say "running in $image"
}

# What a step's script sees of the job's environment: what GitHub sets, and what the steps of the Swift jobs set for themselves.
# Never a variable named a token, whoever set it.
run_step() {
  local name passed=()
  for name in $(compgen -e); do
    case $name in
      *TOKEN*) ;;
      CI | GITHUB_* | RUNNER_* | AGENCY_* | EVENT | BASE | BUILD_STATE) passed+=(--env "$name") ;;
    esac
  done
  exec docker exec "${passed[@]}" --workdir "$PWD" "$CONTAINER" bash -e -o pipefail "$1"
}

case "${1-}" in
  start) start ;;
  run) run_step "$2" ;;
  *) say "usage: swift-container.sh start|run <file>"; exit 2 ;;
esac
