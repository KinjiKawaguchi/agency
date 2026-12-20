# Workflows

Which workflow decides what, and why each one that listens to pull requests does. `docs/ci-workflows.md` says what each workflow does and how they fit together; this file says what a
workflow's result is for, and it is the place a new listener to pull requests is accounted for. `scripts/ci/check_workflow_readme.py` (run by `scripts/test/test_check_workflow_readme.py`
in `linux-scripts`) fails for a workflow with no row in the first table, a row whose triggers are not the file's, a `required` row other than `pr.yml`, and a workflow that listens to
`pull_request` and has no row in the second table.

What a workflow decides is one of:

- `required`: the one check the ruleset requires, `pr-result` of `pr.yml`. It stands for the areas the change picked, the title, the owner line, the names of the script files and the files put back.
- `area`: a reusable workflow that `pr.yml` calls when the change needs it. `pr-result` judges its jobs, and `main.yml` calls it again after each push to `main`.
- `daemon`: the merge daemon judges it, and a red one stops a merge, though the ruleset does not require it: a check that `.github/advisory-checks` does not list, and the run of `main.yml` after a push, which the daemon reads to know whether `main` is red.
- `advisory`: it reports beside `pr-result` and stops nothing by itself. `.github/advisory-checks` lists its checks (the daemon reads that file from `main`), and `pr-advisory.yml` runs them in a group of its own.
- `release`: it builds, signs, names or publishes a release (`docs/releasing.md`).
- `report`: it runs on a schedule, by hand or after a push to `main`, and opens an issue, posts, saves or measures. No check of a pull request reads it.

## Every workflow

| Workflow | Triggers | Decides |
| --- | --- | --- |
| `android-client.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `android-inbox.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `android-play-internal.yml` | `workflow_dispatch` | `release` |
| `android-protocol.yml` | `schedule`, `workflow_call`, `workflow_dispatch` | `area` |
| `apple-build.yml` | `schedule`, `workflow_call`, `workflow_dispatch` | `area` |
| `apple-mutants.yml` | `push`, `workflow_call`, `workflow_dispatch` | `advisory` |
| `apple-optimized.yml` | `push`, `schedule`, `workflow_dispatch` | `report` |
| `apple-page-spike.yml` | `workflow_dispatch` | `report` |
| `apple-page-tests.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `apple-testflight.yml` | `workflow_dispatch` | `release` |
| `apple.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `conflict-notice.yml` | `push`, `schedule`, `workflow_dispatch` | `report` |
| `criteria.yml` | `pull_request` | `daemon` |
| `desktop-captures.yml` | `workflow_dispatch` | `report` |
| `desktop-mutants.yml` | `workflow_call`, `workflow_dispatch` | `advisory` |
| `desktop-prototype.yml` | `schedule`, `workflow_call`, `workflow_dispatch` | `area` |
| `desktop-qualify.yml` | `workflow_dispatch` | `report` |
| `desktop-windows-installer.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `desktop-windows.yml` | `push`, `schedule`, `workflow_dispatch` | `report` |
| `desktop-words.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `e2e.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `macos.yml` | `push`, `schedule`, `workflow_call`, `workflow_dispatch` | `advisory` |
| `main-full-start.yml` | `schedule`, `workflow_dispatch` | `report` |
| `main.yml` | `merge_group`, `push`, `workflow_dispatch` | `daemon` |
| `mutation-client-protocol.yml` | `workflow_call` | `area` |
| `mutation-judge.yml` | `workflow_dispatch` | `report` |
| `mutation-kotlin.yml` | `workflow_call` | `advisory` |
| `mutation-nightly.yml` | `schedule`, `workflow_dispatch` | `report` |
| `mutation-python.yml` | `workflow_call` | `area` |
| `mutation-rust.yml` | `workflow_call` | `advisory` |
| `pr-advisory.yml` | `pull_request` | `advisory` |
| `pr-changes.yml` | `pull_request` | `advisory` |
| `pr.yml` | `pull_request`, `workflow_dispatch` | `required` |
| `proto-kani.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `prune-caches.yml` | `push`, `schedule`, `workflow_dispatch` | `report` |
| `release-android.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | `release` |
| `release-desktop.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | `release` |
| `release-please.yml` | `push`, `workflow_dispatch` | `release` |
| `release-resolve-ref.yml` | `workflow_call` | `release` |
| `release-sbom.yml` | `pull_request`, `workflow_call` | `release` |
| `release-snapshot.yml` | `workflow_call`, `workflow_dispatch` | `release` |
| `release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | `release` |
| `renovate-go.yml` | `pull_request` | `advisory` |
| `repo.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `rust.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `tla-model.yml` | `workflow_call` | `area` |
| `web.yml` | `workflow_call`, `workflow_dispatch` | `area` |
| `weekly-flaky.yml` | `schedule`, `workflow_dispatch` | `report` |
| `weekly-shifted-clock.yml` | `schedule`, `workflow_dispatch` | `report` |
| `workflows.yml` | `workflow_call`, `workflow_dispatch` | `area` |

## Listeners to pull requests other than pr.yml

`pr.yml` is the entry for pull requests (agency#1823). Each workflow below keeps a `pull_request` trigger of its own, for the reason in its row. A new listener is a row here, with its reason and the issue that asked for it (`—` where there is none), in the pull request that adds it.
The run of each is judged by the merge daemon unless `.github/advisory-checks` lists its check.

| Workflow | Reason | Issue |
| --- | --- | --- |
| `criteria.yml` | Holds an implementation to the criteria its issue was given as tests. It reads pull requests through the API only and runs the default branch's script, so that a pull request cannot change the code that judges it. | agency#1747 |
| `pr-advisory.yml` | The checks that report beside `pr-result` (the mutants of the Rust crates, of the desktop, of the Apple package and of the Kotlin modules, and the Rust tests on macOS) have a run and a concurrency group of their own, so that `pr.yml` ends at `pr-result` and the run of the next push never waits for a mutation job. | agency#2400 |
| `pr-changes.yml` | Reports recent reversals and the areas that carry no label. It reads the title, the base, the `area:` labels and `reversal:intended` only: an edit or a label that changes none of them has a group of its own and repeats the earlier result. | agency#2222 |
| `release.yml` | Dry run of the node's release builds when a pull request changes the file, the unit script, the release scripts or the install docs, so that the file is tested before it is merged. | — |
| `release-android.yml` | Dry run of the Android release build when a pull request changes the file, the Gradle build or the release scripts: the build and the start-up gate run, up to the signing, which needs a tag. | — |
| `release-desktop.yml` | Dry run of the desktop release build when a pull request changes the file, the desktop's release or packaging folders or the checksum script: the build and the installs run, up to the signing, which needs a tag. | — |
| `release-sbom.yml` | Makes the lists of what the node is made of when a pull request changes a lock file (a dependency update), the script or the file, and runs only this, not the release builds. | — |
| `renovate-go.yml` | Gives a Renovate pull request the go an author gives at green, when Renovate puts the label `merge-by-queue` on it. It holds a token that writes to the pull request and runs the default branch's script only. | agency#2588 |
