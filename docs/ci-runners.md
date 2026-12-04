# CI runners on freccia

Linux jobs of this repository can run on ephemeral self-hosted runners instead of GitHub's hosted ones. Hosted runners run at most 40 jobs at once, and
the queue is what limits how fast pull requests land (#2201).

## How a job picks its runner

The label of a job comes from the repository variable `LINUX_RUNNER`:

| value | where the Linux jobs of `pr` and the merge trains run |
|---|---|
| `ubuntu-latest` (the default, and the value when the variable is not set) | GitHub's hosted runners |
| `freccia-linux` | the runners on freccia |

Only Linux jobs are moved. macOS, Windows, Android and every job that uses a container or Docker stay on hosted runners, chosen per job in the
workflow.

## What a runner on freccia is

- One container per job, made from a fixed image, and removed when the job ends: nothing a job writes outlives it. The workspace is in memory.
- It runs under a user of its own that has no access to the node's data directory or keys, to the members' folders, or to the merge tooling. Before the first job, a test job
  tries to read them and to reach the node, and fails if any attempt works.
- Limits per container (CPU, memory, processes) and a cap on how many run at once, so that the members' sessions and the node keep their share.
- Runner-side admission checks.
- A job gets no secret that a hosted job does not get.

## Rollback

Set the variable back: `gh variable set LINUX_RUNNER --body ubuntu-latest`. New runs go to hosted runners at once; a run that is already on freccia
finishes there. To stop the runners themselves, drain the supervisor (the file `drain` in its state folder) and wait for the running jobs to end.
The rollback is tried once after the first setup and written here with its date.

## Measuring

Queue time is `run_started_at - created_at` of the runs of `pr` and of the merge trains (REST: `actions/runs`), compared on equal days before and
after the move.
