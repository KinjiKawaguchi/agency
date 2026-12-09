# CI runners on freccia

Linux jobs of this repository can run on ephemeral self-hosted runners instead of GitHub's hosted ones. Hosted runners run at most 40 jobs at once, and
the queue is what limits how fast pull requests land (#2201).

## How a job picks its runner

A job that can move chooses its runner from the repository variable `LINUX_RUNNER`:

| value | where the job runs |
|---|---|
| `freccia-linux` | the runners on freccia |
| anything else, or not set (`ubuntu-latest` included) | the job's own GitHub-hosted runner |

The runners on freccia have three labels. `freccia-linux` is the label of the big slots, for the jobs that run long or need the memory: the mutants' plan job and, while `HEAVY_LINUX_RUNNER`
says so (below), the Rust tests, the web tests and the TLA+ models. `agency-mutants` is for
the advisory jobs that hold a runner for tens of minutes, the shards of the Rust mutants and the web mutants, so that the six shards of one pull request never hold the slots
that the required checks of a train wait for. `freccia-small` is for the jobs that run seconds to a few minutes and need little memory (they read the event or a small file, or run
shell and Python tests), so that they never wait in the queue behind a Rust or a web job:

| job | workflow |
|---|---|
| `changes`, `pr-result` | `pr.yml` |
| `pick-advisory` | `pr-advisory.yml` |
| `pr-changes` | `pr-changes.yml` |
| `conflict-markers`, `words`, `vectors-append-only`, `doc-translations` | `repo.yml` |
| `linux-scripts`, `linux-release-scripts`, `linux-packaging-scripts` | `repo.yml` |
| `workflow-lint` | `workflows.yml` |
| `criteria-held` | `criteria.yml` |
| `apple-scripts` | `apple.yml` |

Two of the small jobs stay on a hosted runner for one kind of event: the run of a title or body edit that changes nothing the checks read (`pr-result` of `pr.yml`; `pr-changes` of `pr-changes.yml`, for an edit of the body and a label its report does not read). That run does no check: it waits for the run of the same commit that it follows, for as long as that run lasts (up to three hours, `WAIT_SECONDS` of `scripts/ci/pr_result.py`; a run of an Apple change takes more than a quarter of an hour, agency#2222), and would hold one of the few small slots all that time while the verdict jobs of other pull requests queue behind it. A run that judges (a push, a new pull request, a reopening, a base change, a title or an `area:` label that the report reads) goes to the small label as before. `scripts/test/test_edit_events.py` runs the expression for each event.

A third label, `agency-mutants`, is for the mutation jobs only (the nightly run of `mutation-nightly.yml`, which took over the shards of `mutation-rust` that a pull request does not run any more, agency#3083; `client-protocol`, the mutants of a pull request's lines in the protocol crate, runs on a hosted runner, agency#1736): three runners on freccia carry it and no other label,
so that these advisory jobs run at most three at a time and never hold the runners the required jobs wait for. The runners that carry `freccia-linux` do not take them.
Slots with `agency-mutants` have to be online before a job is moved to it, for the same reason as above.

The Kani proofs (`proto-kani.yml`) are on a hosted runner, whatever the variable says: with the Rust tests holding the slots of `freccia-linux`, the job waited 64 to 90 s for one in 2 of 3 runs, and a hosted runner starts it in 2 to 8 s and proves in the same time (job 138 and 142 s, against 151 to 225 s on freccia). It only reads the build of `main` from the cache and writes nothing.

The heavy jobs of a pull request and of a train (`lint` and `test` of `rust.yml`, `test` of `web.yml`, `held-owner-change` of `tla-model.yml`) are hosted by default and
take the same expression from a variable of their own, `HEAVY_LINUX_RUNNER`: unset, or any value but `freccia-linux`, they run on a hosted runner, whatever `LINUX_RUNNER` says; with
`freccia-linux` they go back to the big slots under the same condition. Hosted is the default because a train's heavy jobs waited 2.3 to 3.5 minutes (90th percentile) for a big
slot, and a hosted runner starts them in 1 to 3 seconds and runs them in the same time (on 2026-12-07, hosted: `rust / lint` 99 s, `rust / test` parts 129 to 193 s, `web / test` parts 114 to 185 s; on freccia:
1.75 to 2.15, 2.55 to 3.4 and 2.5 to 3.05 minutes at the median). The big slots are the fallback: the hosted pool runs at most 40 jobs at once, and if the wait for a hosted runner on trains
passes the wait it replaced, `HEAVY_LINUX_RUNNER` is set to `freccia-linux`.

The variable is the same: `freccia-linux` moves a job to the label its `runs-on` names, under the same condition (not a pull request from a fork), and anything else leaves
every job on its hosted runner. A job that goes to a label with no runner online waits until the run is cancelled, so slots with `freccia-small` and with `agency-mutants` have to be online
before this is merged and before the variable says `freccia-linux`. `scripts/test/test_runner_variable.py` names the jobs that use the small label and the jobs that use the mutants label
(`mutation-rust` of `mutation-rust.yml` and the jobs of `mutation-nightly.yml`; the `plan` job of the mutants, which runs seconds before them, stays on `freccia-linux`).

Only the exact value `freccia-linux` moves a job, so a job that is pinned to a hosted image keeps it whatever the variable says. The runs a pull request from a fork
starts itself (`pull_request`) stay on a hosted runner; the job's `runs-on` says so. Its code reaches freccia only after the lead has read it and
queued it.

A hosted job names `ubuntu-latest`, so that its image moves when GitHub moves it. Only a job whose output is a released binary or package is pinned to `ubuntu-24.04` (`linux` of `release.yml`, `build` of `release-desktop.yml` and of `release-android.yml`: what they build refers to the image's glibc and toolchain), and the jobs that no pull request run has shown on the latest image yet (`publish` of `release.yml`, `verify` and `publish` of `android-play-internal.yml`, `gate` and `sign` of `release-android.yml`), until a run has. Each pin has a comment that says why.

Only Linux jobs are moved. macOS, Windows, Android and every job that uses a container or Docker stay on hosted runners, chosen per job in the
workflow.

A job that runs Gradle stays hosted too, and `scripts/test/test_runner_variable.py` holds that: Gradle fetches dependencies from Maven Central while the job runs,
and Central answers `429 Too Many Requests` to the one address every runner on freccia shares, so a job there goes red for a reason that has nothing to do with the
change it tests. Caching one artifact does not help, because any artifact the cache lacks fails the same way.

## What a runner on freccia is

- One container per job, made from a fixed image, and removed when the job ends: nothing a job writes outlives it. The workspace is in memory.
- It runs under a user of its own that has no access to the node's data directory or keys, to the members' folders, or to the merge tooling. Before the first job, a test job
  tries to read them and to reach the node, and fails if any attempt works.
- Limits per container (CPU, memory, processes) and a cap on how many run at once, so that the members' sessions and the node keep their share.
- Runner-side admission checks.
- `AGENCY_RUST_CACHE=off` in a runner's environment turns the Rust build cache off there (`.github/actions/setup-rust`): it is neither restored
  nor saved, and the job builds the dependencies itself. The cache of the Kani proofs' build of the
  dependencies (`proto-kani.yml`) reads the same switch, through the `cache` output of `setup-rust`: off, the job builds as it did before it. Unset, or any other value, keeps the cache. The runners on freccia that carry `freccia-linux` set it (the thalys runners keep the cache, which comes down there at 12 to 35 MB/s): on freccia the
  347 MB cache came down at 2.6 to 2.9 MB/s (112 to 125 s), while building without it took no longer than with it (`rust / test` built in
  169 to 228 s without the cache and in 177 to 188 s with it, on 2026-12-05). Remove it from a runner's environment when its download
  is fast again; no change to the repository is needed.
- A job gets no secret that a hosted job does not get, and its `GITHUB_TOKEN` is read-only. `scripts/test/test_self_hosted_routing.py` checks, over all the workflows (`.yml` and `.yaml`), what a job must meet unless its `runs-on` is plainly a GitHub-hosted label (a literal `ubuntu-*`, `windows-*` or `macos-*` label, or a matrix of such literals; an expression, an input, any other label or a runner group is judged):
  - its workflow is started only by `push`, `merge_group`, `pull_request` or `workflow_dispatch`; a reusable workflow qualifies only when every workflow that calls it does;
  - it declares `permissions` with no write scope and no `id-token`, and for a reusable workflow the grant of each call counts too (a reusable job's token is capped by its caller's grant, and a reusable workflow without `permissions` inherits it);
  - it has no `container:` or `services:`, and no step that names docker, sudo or apt (this last check is a help, not a guarantee: a script or an action can do the same);
  - a call of a reusable workflow (by `./` path or by its full name) that can reach such a job passes no `secrets:`, and never `secrets: inherit`; a call of another repository's reusable workflow is judged the same way, and its call needs a read-only grant and an allowed trigger too;
  - the release and publish jobs stay on hosted runners.

## Rollback

The heavy jobs back to the big slots: `gh variable set HEAVY_LINUX_RUNNER --body freccia-linux`; hosted again: `gh variable delete HEAVY_LINUX_RUNNER`. Both take effect for the runs that start
after it.

Everything else on freccia: set the variable back: `gh variable set LINUX_RUNNER --body ubuntu-latest` (or delete it). New runs go to hosted runners at once; a run that is already on freccia
finishes there. To stop the runners themselves, drain the supervisor (the file `drain` in its state folder) and wait for the running jobs to end.
The rollback is tried once after the first setup and written here with its date.

## Measuring

Queue time is `run_started_at - created_at` of the runs of `pr` and of the merge trains (REST: `actions/runs`), compared on equal days before and
after the move.
