# Workflows

Every file in this folder has a row in the table below: its triggers (the events that start it) and what it does. `scripts/test/test_workflows_readme.py`
fails for a workflow with no row, a row for a file that is not here, and a row whose triggers are not the file's, so a change to a workflow's triggers
changes this file in the same pull request.

How they fit together:

- **A pull request** runs `ci.yml`, whose jobs call the reusable check workflows (`repo`, `rust`, `apple`, `web`, `e2e`, `workflows`): these checks are the
  required ones today. `pr.yml` runs beside it: `changes` picks the areas the change needs (`scripts/ci/pick-checks.py`), each picked area calls its
  reusable workflow, and `pr-result` judges them; its checks are advisory until the ruleset requires `pr-result`. The Android, desktop, mutation and proof
  workflows are also called from it when their area is picked (the mutation and proof ones are advisory, and are not part of `pr-result`'s verdict), and still run on
  a pull request by their own trigger beside it until those are dropped. The workflows that read a pull request through the API only
  (`criteria`, `machine-ready`, `pr-changes`, `pr-title`) run beside them.
- **A reusable workflow** has `workflow_call` (and `workflow_dispatch`, to run it by hand from the Actions tab). Its checks report as `<job of the caller> / <job>`
  when another workflow calls it, and by the job's own name when it runs by its own trigger.
- **A release** is made by `release-please.yml`: it keeps the release pull request open, and merging it tags the release and calls the release workflows
  with the tag. `docs/releasing.md` says how.
- **Setup that jobs share** is in the composite actions of `.github/actions/`.
- **Runners**: the Linux jobs of the checks (every workflow that is not a release, a signature or an approval) run on the runner that the repository variable
  `CI_LINUX_RUNNER` names, and on a GitHub-hosted one when it is empty or unset (the default). The value is a JSON list of labels:
  `gh variable set CI_LINUX_RUNNER --body '["self-hosted","linux"]'` moves them, `gh variable delete CI_LINUX_RUNNER` moves them back, and each takes effect for the runs
  that start after it. A pull request from a fork, and one whose head repository is not known, always runs on a hosted runner. The Windows and macOS jobs, the release,
  signing and publishing workflows, and the two that act from a `workflow_run` (`machine-ready`, `approve-release-checks`) are hosted whatever the variable says.
  `scripts/test/test_runner_variable.py` holds each job to the one expression, and a new workflow to a decision.

| Workflow | Triggers | What it does |
| --- | --- | --- |
| `android-client.yml` | `pull_request`, `push`, `workflow_call`, `workflow_dispatch` | The Kotlin client of the Android app: its Gradle build and unit tests. |
| `android-inbox.yml` | `pull_request`, `push`, `workflow_call`, `workflow_dispatch` | The Compose inbox and the app around it (`compose-inbox`): build, unit tests, the release admission check and the comparison of the previews; and the `mock-webview` job. |
| `android-play-internal.yml` | `workflow_dispatch` | By hand: verifies the signed checksums of an `android-release` run of a release tag and publishes its AAB to the internal test track of Google Play. |
| `android-protocol.yml` | `pull_request`, `push`, `workflow_call`, `workflow_dispatch` | The native protocol library of the Android app: its Rust checks, both APK variants, their size and alignment, and a run on an emulator with 16 KB memory pages. |
| `android-release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release build of the Android app (AAB and APK), its start-up gate on an emulator and checksums signed with Sigstore; called by `release-please.yml` with a tag. |
| `apple.yml` | `workflow_call`, `workflow_dispatch` | The iPhone app's Swift package and its release scripts, tested on Linux (`apple-package`, `apple-scripts`). |
| `approve-release-checks.yml` | `workflow_run` | Approves the held `ci.yml` run of a release pull request's newest commit, so that its required checks can report. |
| `ci.yml` | `merge_group`, `pull_request`, `push`, `workflow_dispatch` | Calls the `repo`, `rust`, `apple`, `web`, `e2e` and `workflows` workflows: the checks the ruleset requires, and the run after each push to `main`. |
| `criteria.yml` | `pull_request` | Holds an implementation to the criteria its issue was given as tests (`scripts/ci/criteria.md`). |
| `desktop-prototype.yml` | `pull_request`, `push`, `workflow_call`, `workflow_dispatch` | The desktop prototype's inbox: format, build, tests, lint and mutants, on Linux and on Windows. |
| `desktop-release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release build of the desktop app (Debian package, AppImage and the Windows installer), each started after a real install, and checksums signed with Sigstore. |
| `desktop-windows-installer.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The Windows installer built and run on a hosted Windows runner, with a stand-in for the app. |
| `e2e.yml` | `workflow_call`, `workflow_dispatch` | The end-to-end runs: the web client in a browser against the mock node (`browser`), and against real nodes (`nodes`). |
| `flaky-weekly.yml` | `schedule`, `workflow_dispatch` | Every Monday, posts the tests that passed only on a retry on the standing issue. |
| `machine-ready.yml` | `workflow_run` | Sets and takes off `merge-ready` for a pull request that needs no reviewer (`scripts/ci/machine-ready.md`). |
| `mutation-rust.yml` | `pull_request`, `workflow_call` | Mutation testing of the Rust lines a pull request changes, in the root workspace (shards) and in `crates/agency-client-protocol` (`client-protocol`): a survivor makes the check red, and it is advisory. |
| `mutation-web.yml` | `pull_request`, `workflow_call` | Mutation testing of the web lines a pull request changes (advisory). |
| `pr-changes.yml` | `pull_request` | Reports recent reversals and the areas that carry no label (advisory). A body edit or a label other than `area:` runs nothing and repeats the newest earlier result. |
| `pr-title.yml` | `pull_request` | Checks that the title is a Conventional Commits title: it becomes the commit title of the squash merge. |
| `pr.yml` | `pull_request`, `workflow_dispatch` | `changes` picks the areas, each picked area calls its workflow, and `pr-result` says whether every picked area passed. By hand it picks every area and counts only on a snapshot branch (`test/keep-data-vX.Y.Z`), where `release-snapshot.yml` runs it. An edit of the title or body runs no area and cancels nothing: `pr-result` repeats the newest earlier result of the commit. |
| `proto-kani.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The Kani proofs of the protocol crate's acceptance gates (`docs/proto-proofs.md`; advisory). |
| `release-please.yml` | `push` | Keeps the release pull request open on `main`, tags a merged one and calls the release workflows with the tag. |
| `release-snapshot.yml` | `workflow_call`, `workflow_dispatch` | Keeps what a node release wrote under `testdata/releases/` and opens the pull request for it. |
| `release.yml` | `pull_request`, `workflow_call`, `workflow_dispatch` | The release builds of the node for Linux: tarball, Debian package, lists of what it is made of, and signed checksums for a tag. |
| `repo.yml` | `workflow_call`, `workflow_dispatch` | The text checks (conflict markers, words, doc translations), the append-only test vectors, the tests of the scripts, and the snapshot of the newest release. |
| `resolve-ref.yml` | `workflow_call` | Names the commit a release workflow builds, once, so that every job of a release builds the same one. |
| `rust.yml` | `workflow_call`, `workflow_dispatch` | Rust: format, the tests of the workspace, clippy and the generated TypeScript bindings. |
| `sbom.yml` | `pull_request`, `workflow_call` | The lists of what the node is made of (SBOMs): its Rust crates and the web client's npm packages. |
| `shifted-clock.yml` | `schedule`, `workflow_dispatch` | Every Monday, runs the web tests as if it were other days and posts the days that broke a test. |
| `tla-model.yml` | `pull_request`, `workflow_call` | TLC checks the TLA+ model of the held owner change, and that each deliberate break of it is caught (advisory). |
| `web.yml` | `workflow_call`, `workflow_dispatch` | The web client: its tests and build. |
| `workflows.yml` | `workflow_call`, `workflow_dispatch` | Lints the workflows (actionlint, zizmor) and checks the accepted findings. |
