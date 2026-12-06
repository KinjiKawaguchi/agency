# Workflows

Every file of `.github/workflows/` has a row in the table below: its triggers (the events that start it) and what it does. `scripts/test/test_workflows_table.py`
fails for a workflow with no row, a row for a file that is not there, and a row whose triggers are not the file's, so a change to a workflow's triggers
changes this file in the same pull request. This file is not in `.github/workflows/` because a change there needs a token with the workflow scope, which the
merge daemon's runner does not have: a table of every workflow, edited by every change that adds one, would keep trains from merging.

How they fit together:

- **A pull request** runs `pr.yml`: `changes` picks the areas the change needs (`scripts/ci/pick-checks.py`), each picked area calls its reusable
  workflow (`repo`, `rust`, `apple`, `web`, `e2e`, `workflows`, the Android, desktop and proof workflows), and `pr-result` judges them and the title:
  it is the one check the ruleset requires. The mutation workflows and the desktop's mutants (`desktop-mutants`) are called from it too, and report beside `pr-result` (`.github/advisory-checks`); so does the `macos` area (`macos.yml`),
  which has no trigger on a pull request of its own.
  The workflows that read a pull request through the API only (`criteria`, `pr-changes`) and the dry runs of the release builds
  (`release`, `sbom`, `android-release`, `desktop-release`, on their own paths) run beside it; `scripts/test/test_called_workflows.py` lists every
  workflow that listens to pull requests.
- **A push to `main`** runs `ci.yml`, which calls every check whatever the change, so that a break across areas is found once per merge.
- **A reusable workflow** has `workflow_call` (and `workflow_dispatch`, to run it by hand from the Actions tab). Its checks report as `<job of the caller> / <job>`
  when another workflow calls it, and by the job's own name when it runs by its own trigger.
- **A release** is made by `release-please.yml`: it keeps the release pull request open, and merging it tags the release and calls the release workflows
  with the tag. `docs/releasing.md` says how.
- **Setup that jobs share** is in the composite actions of `.github/actions/`.
- **Runners**: a job that `docs/ci-runners.md` allows on the runners on freccia has a `runs-on` that is `freccia-linux` (or `freccia-small`, for the jobs that run seconds, or `agency-mutants`, for the shards of the mutants and the web mutants) when the repository variable `LINUX_RUNNER`
  says `freccia-linux` and the run is not a pull request from a fork, and its own GitHub-hosted label otherwise (the variable unset, empty or any other value, a fork's
  pull request, or one whose head repository is not known). Every other job names its hosted runner and nothing else. `scripts/test/test_runner_variable.py` holds
  the expression and says what it gives for each kind of run.

| Workflow | Triggers | What it does |
| --- | --- | --- |
| `android-client.yml` | `push`, `workflow_call`, `workflow_dispatch` | The Kotlin client of the Android app: its Gradle build and unit tests. |
| `android-inbox.yml` | `push`, `workflow_call`, `workflow_dispatch` | The Compose inbox and the app around it (`compose-inbox`): build, unit tests, the release admission check and the comparison of the previews; and the `mock-webview` job. |
| `android-play-internal.yml` | `workflow_dispatch` | By hand: verifies the signed checksums of an `android-release` run of a release tag and publishes its AAB to the internal test track of Google Play. |
| `android-protocol.yml` | `push`, `workflow_call`, `workflow_dispatch` | The native protocol library of the Android app: its Rust checks, both APK variants, their size and alignment, and a run on an emulator with 16 KB memory pages. |
| `android-release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release build of the Android app (AAB and APK), its start-up gate on an emulator and checksums signed with Sigstore; called by `release-please.yml` with a tag. |
| `apple.yml` | `workflow_call`, `workflow_dispatch` | The iPhone app's Swift package and its release scripts, tested on Linux (`apple-package` in the debug build, with the build of `main` kept in a cache and the files that did not change given back their times, and `apple-scripts`). |
| `apple-optimized.yml` | `push`, `schedule`, `workflow_dispatch` | The Swift package's tests in the optimizer's build, off pull requests and merge trains: after a push to `main` that changes the package or what its tests read, each night, and by hand. A failed run on `main` opens an issue (`area:apple`) or comments on the open one. |
| `ci.yml` | `merge_group`, `push`, `workflow_dispatch` | Calls the `repo`, `rust`, `apple`, `web`, `e2e` and `workflows` workflows after each push to `main`, whatever the change: the merge daemon reads this run to know whether `main` is red. |
| `criteria.yml` | `pull_request` | Holds an implementation to the criteria its issue was given as tests (`scripts/ci/criteria.md`). |
| `desktop-captures.yml` | `workflow_dispatch` | The screens the desktop prototype and the app draw, in each width, theme, state and language, as pictures: by hand only. |
| `desktop-mutants.yml` | `workflow_call`, `workflow_dispatch` | The desktop's deciding-line mutants (`mutants.py`, `client_mutants.py`, `inbox_mutants.py`, `decide_mutants.py`, one job each, Linux): advisory, called by `pr.yml` when the desktop's code or the scripts change, skipped by the merge train's drafts. |
| `desktop-prototype.yml` | `push`, `schedule`, `workflow_call`, `workflow_dispatch` | The desktop app's checks (`inbox`): format, build, tests, lint (Linux only), the start test and its mutants, with the build of the dependencies cached from main. A pull request runs it on Linux through `pr.yml`; `desktop-windows.yml` and the release run it on Windows. |
| `desktop-windows.yml` | `push`, `schedule`, `workflow_dispatch` | The desktop app's Windows checks, off pull requests: `desktop-prototype.yml` on windows-2022 and the installer, after a push to main that changes the desktop and each night. A failure on main opens an issue labelled `area:desktop`, or comments on the one still open. |
| `desktop-words.yml` | `workflow_call`, `workflow_dispatch` | The words the desktop generates from the web's (`desktop/tools/inbox-words.mjs`), checked against the web, with the guard's tests and mutants. Node only: a change to the web's words the desktop reads runs this and not the desktop's build. |
| `desktop-release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release build of the desktop app (Debian package, AppImage and the Windows installer), each started after a real install, and checksums signed with Sigstore. |
| `desktop-windows-installer.yml` | `workflow_call`, `workflow_dispatch` | The Windows installer built and run on a hosted Windows runner, with a stand-in for the app; called by `desktop-windows.yml`. |
| `e2e.yml` | `workflow_call`, `workflow_dispatch` | The end-to-end runs: the web client in a browser against the mock node (`browser`), and against real nodes (`nodes`). |
| `flaky-weekly.yml` | `schedule`, `workflow_dispatch` | Every Monday, posts the tests that passed only on a retry on the standing issue. |
| `macos.yml` | `push`, `schedule`, `workflow_call`, `workflow_dispatch` | The Rust tests inside `agency-node` and `agency-adapters` (`--lib`) on macOS, where `cfg(target_os = "macos")` code is compiled (advisory). A pull request runs it as the `macos` area when a file named in `MACOS_CODE` (`scripts/ci/pick-checks.py`) changes, or when a changed file under `crates/` adds or removes a line that names `target_os = "macos"` or `target_vendor = "apple"` (the picker reads the changed lines for it, `LINE_RULES`); it also runs after each merge to `main` (a newer push replaces the run of the one before) and every Monday. |
| `mutation-rust.yml` | `workflow_call` | Mutation testing of the Rust lines a pull request changes, in the root workspace (shards) and in `crates/agency-client-protocol` (`client-protocol`): a survivor makes the check red, and it is advisory. |
| `mutation-web.yml` | `workflow_call` | Mutation testing of the web lines a pull request changes (advisory). |
| `pr-changes.yml` | `pull_request` | Reports recent reversals and the areas that carry no label (advisory). A body edit or a label other than `area:` runs nothing and repeats the newest earlier result. |
| `pr.yml` | `pull_request`, `workflow_dispatch` | `changes` picks the areas, each picked area calls its workflow, and `pr-result`, the one required check, says whether every picked area passed and whether the title is one a release can be made from. By hand it picks every area and counts only on a snapshot branch (`test/keep-data-vX.Y.Z`), where `release-snapshot.yml` runs it. An edit of the title or body runs no area and cancels nothing: `pr-result` follows the areas of the newest earlier result of the commit and checks the title as it is now. `renovate-go` and `renovate-stop` run after it for a pull request of Renovate (the first is in `renovate-go.yml` below). `renovate-stop` runs after it for a pull request of Renovate whose `pr-result` is red: a judged job that fails in the same step on two pushes in a row, while main is not red, gets the label `stop-updating` and a comment that says what failed, so that Renovate stops rebasing it until the label is removed (`scripts/ci/renovate_stop.py`). |
| `prune-caches.yml` | `schedule`, `workflow_dispatch` | Keeps the newest two entries of each Rust cache and deletes the older ones (`scripts/ci/prune_caches.py`), so that the churn of `Cargo.lock` does not fill the 10 GB of caches with generations nobody reads. Each night and by hand, from `main` only. |
| `proto-kani.yml` | `push`, `workflow_call`, `workflow_dispatch` | The Kani proofs of the protocol crate's acceptance gates (`docs/proto-proofs.md`), one job for each group of harnesses in `scripts/ci/kani-groups.json` (one group, its harnesses on parallel threads), counted by `pr-result` when a change picks the proofs. The crate's dependencies built for Kani are kept in a cache that only a run of main saves: main runs the proofs after a push that changes this workflow, an action or the groups, since `ci.yml` does not run them, and by hand to renew the build. |
| `renovate-go.yml` | `pull_request` (labeled) | When Renovate puts the label `merge-by-queue` on one of its pull requests (an update that it would have merged), gives it the go an author gives at green: a comment that names the head, then the label `merge-ready`, once `pr-result` has passed at that head, no commit is not Renovate's, and the label `hold` or `stop-updating` is not on it (`scripts/ci/renovate_go.py`). The job `renovate-go` of `pr.yml` does the same when the checks pass after the label is on. Renovate does not merge: a merge made outside the queue moves `main` under the pull requests being tested together. The way back is in the description of `renovate.json`. |
| `release-please.yml` | `push`, `workflow_dispatch` | Keeps the release pull request open on `main`, tags a merged one and calls the release workflows with the tag. A run by hand from `main` approves the held `pr.yml` runs of the open release pull requests (their checks start only then). |
| `release-snapshot.yml` | `workflow_call`, `workflow_dispatch` | Keeps what a node release wrote under `testdata/releases/` and opens the pull request for it. |
| `release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release builds of the node for Linux: tarball, Debian package, lists of what it is made of, and signed checksums for a tag. |
| `repo.yml` | `workflow_call`, `workflow_dispatch` | The text checks (conflict markers, words, doc translations), the append-only test vectors, the tests of the scripts, and the snapshot of the newest release. |
| `resolve-ref.yml` | `workflow_call` | Names the commit a release workflow builds, once, so that every job of a release builds the same one. |
| `rust.yml` | `workflow_call`, `workflow_dispatch` | Rust: format and clippy (`lint`), the tests of the workspace in four parts, each building only its own test binaries (`test`, parts from `scripts/ci/rust_test_parts.py`), and the generated TypeScript bindings. |
| `sbom.yml` | `pull_request`, `workflow_call` | The lists of what the node is made of (SBOMs): its Rust crates and the web client's npm packages. |
| `shifted-clock.yml` | `schedule`, `workflow_dispatch` | Every Monday, runs the web tests as if it were other days and posts the days that broke a test. |
| `tla-model.yml` | `workflow_call` | TLC checks the TLA+ models of the held owner change and of a seat's claim, and that each deliberate break of them is caught; counted by `pr-result` when a change picks the proofs. |
| `web.yml` | `workflow_call`, `workflow_dispatch` | The web client: its tests and build. |
| `workflows.yml` | `workflow_call`, `workflow_dispatch` | Lints the workflows (actionlint, zizmor) and checks the accepted findings. |
