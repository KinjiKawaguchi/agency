# CI runners on freccia

Linux jobs of this repository can run on ephemeral self-hosted runners instead of GitHub's hosted ones. Hosted runners run at most 40 jobs at once, and
the queue is what limits how fast pull requests land (#2201).

## How a job picks its runner

A job that can move chooses its runner from the repository variable `LINUX_RUNNER`:

| value | where the job runs |
|---|---|
| `freccia-linux` | the runners on freccia |
| `trains` | the runners on freccia for the runs of a merge train, and the job's own GitHub-hosted runner for every other run |
| anything else, or not set (`ubuntu-latest` included) | the job's own GitHub-hosted runner |

A run of a merge train is a pull request of this repository whose head branch starts with `train/` (the merge daemon and the lead's trains open them). The
`pull_request` event is the only one that has a head branch (`github.head_ref` is empty for a push, a merge group and a run by hand), and the condition that
keeps a fork off the runners holds first: a pull request from a fork that names its branch `train/x` has another head repository, so its jobs stay on hosted runners.
Writing to this repository, which creating a branch needs, is what already let a person's pull request reach `freccia-linux`.

The runners on freccia have two labels. `freccia-linux` is for the jobs that run long or need the memory (the Rust tests, the mutation shards, the web tests). `freccia-small`
is for the jobs that run seconds and only read the event or a small file, so that they never wait in the queue behind a Rust or a web job:

| job | workflow |
|---|---|
| `changes`, `pr-result` | `pr.yml` |
| `pr-changes` | `pr-changes.yml` |
| `conflict-markers`, `words`, `vectors-append-only`, `doc-translations` | `repo.yml` |
| `workflow-lint` | `workflows.yml` |
| `criteria-held` | `criteria.yml` |
| `apple-scripts` | `apple.yml` |

The variable is the same: `freccia-linux` moves a job to the label its `runs-on` names, under the same condition (not a pull request from a fork), `trains` does so for
the runs of a merge train only, and anything else leaves every job on its hosted runner. A job that goes to a label with no runner online waits until the run is cancelled, so slots with `freccia-small` have to be online
before this is merged and before the variable says `freccia-linux`. `scripts/test/test_runner_variable.py` names the jobs that use the small label.

Only the exact values `freccia-linux` and `trains` move a job, so a job that is pinned to a hosted image keeps it whatever the variable says. The runs a pull request from a fork
starts itself (`pull_request`) stay on a hosted runner; the job's `runs-on` says so. Its code reaches freccia only after the lead has read it and
queued it.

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
- A job gets no secret that a hosted job does not get, and its `GITHUB_TOKEN` is read-only. `scripts/test/test_self_hosted_routing.py` checks, over all the workflows (`.yml` and `.yaml`), what a job must meet unless its `runs-on` is plainly a GitHub-hosted label (a literal `ubuntu-*`, `windows-*` or `macos-*` label, or a matrix of such literals; an expression, an input, any other label or a runner group is judged):
  - its workflow is started only by `push`, `merge_group`, `pull_request` or `workflow_dispatch`; a reusable workflow qualifies only when every workflow that calls it does;
  - it declares `permissions` with no write scope and no `id-token`, and for a reusable workflow the grant of each call counts too (a reusable job's token is capped by its caller's grant, and a reusable workflow without `permissions` inherits it);
  - it has no `container:` or `services:`, and no step that names docker, sudo or apt (this last check is a help, not a guarantee: a script or an action can do the same);
  - a call of a reusable workflow (by `./` path or by its full name) that can reach such a job passes no `secrets:`, and never `secrets: inherit`; a call of another repository's reusable workflow is judged the same way, and its call needs a read-only grant and an allowed trigger too;
  - the release and publish jobs stay on hosted runners.

## Rollback

Set the variable back: `gh variable set LINUX_RUNNER --body ubuntu-latest` (or delete it). New runs go to hosted runners at once; a run that is already on freccia
finishes there. To stop the runners themselves, drain the supervisor (the file `drain` in its state folder) and wait for the running jobs to end.
The rollback is tried once after the first setup and written here with its date.

## Measuring

Queue time is `run_started_at - created_at` of the runs of `pr` and of the merge trains (REST: `actions/runs`), compared on equal days before and
after the move.
