# CI runners

Every job of this repository runs on a runner GitHub hosts. The jobs of the checks once ran, in part, on runners of the lab (to keep the queue short, #2201); they do not any more, and no
workflow names one. A job names its image in `runs-on` as a literal label, or takes it from a matrix of literal labels. It does not pick a runner by a repository variable, an input or an
expression, and it does not name a label of ours, a runner group or `self-hosted`: such a job would wait until its run is cancelled for a machine that is not there.
`scripts/test/test_hosted_runners_only.py` reads every workflow (`.yml` and `.yaml`) and fails for a job that does.

## Which image

A hosted job names `ubuntu-latest`, so that its image moves when GitHub moves it. Only a job whose output is a released binary or package names an image, so that it moves in a pull request that has
shown a run on the next one: `linux` of `release.yml` and `build` of `release-android.yml` name `ubuntu-26.04` (the first builds in an Ubuntu 22.04 container, and the second installs the JDK, the Android
packages and the NDK by version, so the image gives the host's own tools only). `build` of `release-desktop.yml` stays on `ubuntu-24.04`: it builds on the runner itself, so its Debian package and AppImage need the
glibc of the image, and `smoke` starts them in an `ubuntu:24.04` container; a newer image would raise what the desktop needs, which is a decision for the project, not an update. The jobs that no pull request run
can show on a newer image stay on `ubuntu-24.04` until a run has: `publish` of `release.yml` runs for a tag only, and `verify` and `publish` of `android-play-internal.yml` run from main with the Play credentials.
Each pin has a comment that says why.
macOS, Windows and Xcode jobs name their image the same way (`macos-26`, `macos-latest`, `windows-2025`, `xcode-27`, and `macos-15` for the Muter run of `apple-mutants.yml`).

## What a hosted runner limits

- **Six hours a job.** GitHub ends a hosted job at 360 minutes, whatever its `timeout-minutes` says, so no job asks for more: the shards of the nightly mutants (`mutation-nightly.yml`) are six, each
  allowed 360 minutes with 320 for the mutants themselves, and the first pass of each stops early enough for the second to have its time. `test_mutation_nightly_workflow.py` holds the numbers.
- **40 jobs at once** (a smaller number on a smaller plan): the queue is what limits how fast pull requests land (#2201), so a job that only waits holds a runner for as long as it waits. The run of a
  plain edit of a pull request's title or body (`pr-result` of `pr.yml`, `pr-changes` of `pr-changes.yml`) only waits for the run of the same commit that it follows, for as long as that run lasts
  (up to three hours, `WAIT_SECONDS` of `scripts/ci/pr_result.py`: a run of an Apple change takes more than a quarter of an hour, agency#2222), and its job allows 200 minutes.
- **Maven Central answers `429 Too Many Requests`** to an address that asks too often, and a hosted runner's address is shared. A job that runs Gradle therefore reads the cache of the dependencies that
  `compose-inbox` saves on main (`android-inbox.yml`), holding what each Gradle job needs (the app's shards, the previews, the WebView tests and PIT among them), and runs through
  `android/tools/gradle_retry.py`, which retries a 429 at once on Google's mirror of Central (`-PcentralMirror=google`; the mirror does not limit a runner's address, and what it serves is checked
  against `android/gradle/verification-metadata.xml` as Central's is), then waits as the repository asks (`Retry-After`, at most three minutes) and tries again. Caching one artifact does not
  help: any artifact the cache lacks fails the same way, so a job whose Gradle call resolves something no fetch step of `compose-inbox` resolves gets a fetch step there.
  The key and the prefixes of the entry are computed in one place, `.github/actions/android-gradle-key`, which every job that restores it calls. The entry's key starts with the generation, the Gradle version and the plugin versions, and a run restores the entry of its own generation by prefix and no other: after a bump the saved entry would
  otherwise carry the previous version's files, which nothing reads, into every later save (agency#3927). A bump builds from nothing once; a change of any other Gradle file starts from the entry before.
- **A hosted runner has root, Docker and the packages of its image**, and nothing it writes outlives the job. A job that needs a package installs it (`.github/actions/apt-setup`).

## Nightly runs

The two nightly runs start from a `schedule` of their own: `main-full-start.yml` (20:00 UTC, the full run of `main.yml` with `night` set) and `mutation-nightly.yml` (18:00 UTC, 03:00 JST). GitHub may start a scheduled run late, by
hours at times, and may drop one when it is busy. For a nightly run that is acceptable: the next night does the work of a missed one (the nightly mutants keep what they did not judge in `state.json`).

## Caches

The cache of the repository is 10 GB. A cache that every run restores is saved by a run of main only (`.github/actions/cache-on-main`), so that a copy per pull request never evicts the ones main saved;
`scripts/ci/prune_caches.py` keeps the newest entry of each cache that saves one per change. `AGENCY_RUST_CACHE=off` in a runner's environment turns the Rust build cache off
(`.github/actions/setup-rust`): neither restored nor saved; unset, or any other value, keeps it.

## Measuring

Queue time is `run_started_at - created_at` of the runs of `pr` and of the merge trains (REST: `actions/runs`); `scripts/ci/measure_runs.py` reads it, and counts the jobs by the kind of runner they
had in the window it reads (a window from before the lab runners were removed shows both kinds).
