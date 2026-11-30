# How federation scales

What a node's background work costs as the number of orgs, team nodes and teams grows, measured by the federation
load test (agency#529, agency#1068). The design target per node is 10 orgs, 200 hosted teams and 50 peers per org
(agency#209); each of them has a row below. The three are measured one at a time, not together on one node.

A node runs three schedules apart, each pausing after its run: `refresh` reads the view of every team on another
node, then each peer's `about` and the org definitions, and pauses 30 seconds; the push pass pauses 30 seconds; and
the outbox runs as soon as something is queued, and every 2 seconds for retries. `refresh` reads 8 teams at a time
(`READS_AT_ONCE`), so a node that does not answer holds one of the 8 for its timeout, not the whole pass. A
team node answers a view that did not change since the reader's last read with no body (`viewUnchanged`), and a
team node that does not answer is read again only after a wait that grows from 15 seconds to 5 minutes.

## Running the load test

```sh
scripts/load/federation.sh
```

It builds in release mode and runs `crates/agency-node/tests/federation_load.rs`, which is ignored in the usual
test run. Every node runs in one process on the loopback, with memory runtimes, and is reached over HTTP as in
production. The home node is the root of every org, and runs one team of each; the other nodes join every org and
host their teams in each. Each team's view holds 20 requests. A "silent" node accepts connections and never
answers, so each read of a team on it waits for the reader's 8-second timeout.

Each configuration runs a first pass that is not counted, then three passes with nothing changed and three after
a new request in every team's view, 30 seconds apart on the nodes' clocks (so each pass's signed reads are its
own); every pass must read every answering team. Times are medians. CPU is the whole process's during `refresh`,
so it counts the team nodes answering as well as the node reading, at a resolution of 10 ms. "Views" is the size of
the views a pass reads when every view changed; a pass where nothing changed reads no view bodies. "Decision" is one
decision sent from the home node to a team node and applied there. "Home data" is the home node's data directory
after the run.

## Numbers

Machine: AMD EPYC 9115 (16 cores, 32 threads), 1.5 TB of memory, Linux 6.8. Code at `0b71e68d` (main,
2026-11-30), with the load test of this change. The machine was shared while these were taken (a load average of
11 to 16 on its 32 threads), so the times are less exact than those of the quiet machine below; the CPU and the
sizes are the figures to compare.

### A home node reading the teams of other nodes

| orgs | team nodes | teams each per org | silent teams | remote teams | refresh ms, nothing changed | refresh ms, every view changed | push ms | outbox ms | CPU ms per changed pass | views KiB per changed pass | decision ms | home data KiB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2 | 10 | 0 | 20 | 3 | 3 | 1 | 0 | 20 | 96 | 1 | 202 |
| 1 | 5 | 50 | 0 | 250 | 34 | 41 | 19 | 0 | 140 | 1203 | 4 | 2315 |
| 1 | 10 | 200 | 0 | 2000 | 346 | 385 | 173 | 0 | 940 | 9630 | 7 | 18278 |
| 1 | 2 | 10 | 5 | 25 | 8004 | 3 | 2 | 8001 | 0 | 96 | 9 | 217 |
| 1 | 50 | 4 | 0 | 200 | 85 | 122 | 24 | 0 | 150 | 962 | 13 | 2237 |
| 10 | 5 | 4 | 0 | 200 | 34 | 38 | 21 | 0 | 100 | 962 | 4 | 2038 |
| 10 | 10 | 20 | 0 | 2000 | 377 | 422 | 188 | 0 | 950 | 9628 | 5 | 18652 |

The silent node is read again only on the passes where its wait has run out: two of the three passes with nothing
changed, and fewer of the later ones as the wait grows, so the two refresh columns of that row differ for that
reason, not for the views. Before agency#530 and agency#531 (code at `f2b62f1`, 2026-11-27), the same row took
40,013 ms a pass, one timeout per silent team, every pass, with the push pass and the outbox waiting behind it.

### One node hosting 200 teams, read by the org's other nodes

The node hosts 200 teams of one org, and every other node of the org runs its `refresh` at the same time, as their
own loops would.

| reader nodes | hosted teams | reads per pass | all readers' refresh ms, nothing changed | all readers' refresh ms, every view changed | CPU ms per changed pass | views KiB per changed pass |
|---|---|---|---|---|---|---|
| 10 | 200 | 2000 | 320 | 428 | 1160 | 9978 |
| 50 | 200 | 10000 | 2478 | 2467 | 6630 | 49891 |

### Before the org definition was kept parsed

Code at `9ed62632` (2026-11-30), before agency#1110 (a node parsed the org's whole definition from disk for each
read of a team) and agency#1088 (a member's node that missed versions refused the later ones), on the same machine
when it was quiet.

| orgs | team nodes | teams each per org | silent teams | remote teams | refresh ms, nothing changed | refresh ms, every view changed | push ms | outbox ms | CPU ms per changed pass | views KiB per changed pass | decision ms | home data KiB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2 | 10 | 0 | 20 | 3 | 4 | 1 | 0 | 0 | 96 | 1 | 207 |
| 1 | 5 | 50 | 0 | 250 | 38 | 53 | 15 | 0 | 150 | 1203 | 1 | 2483 |
| 1 | 10 | 200 | 0 | 2000 | 867 | 933 | 136 | 0 | 3540 | 9630 | 4 | 21190 |
| 1 | 2 | 10 | 5 | 25 | 8006 | 10 | 1 | 8002 | 10 | 96 | 1 | 222 |
| 1 | 50 | 4 | 0 | 200 | 73 | 79 | 34 | 0 | 280 | 962 | 3 | 4428 |
| 10 | 5 | 4 | 0 | 200 | 35 | 42 | 17 | 0 | 100 | 962 | 1 | 2064 |
| 10 | 10 | 20 | 0 | 2000 | 386 | 428 | 140 | 0 | 1510 | 9628 | 2 | 18963 |

| reader nodes | hosted teams | reads per pass | all readers' refresh ms, nothing changed | all readers' refresh ms, every view changed | CPU ms per changed pass | views KiB per changed pass |
|---|---|---|---|---|---|---|
| 10 | 200 | 2000 | 320 | 392 | 1690 | 9978 |
| 50 | 200 | 10000 | 3495 | 3443 | 14850 | 49891 |

## What the numbers say

- **The target holds on this machine.** 10 orgs, 50 peers in an org, and 200 teams hosted on one node read by 50
  others each take a small part of the 30-second pause. The slowest, 50 readers of 200 teams, took about 2.5 s here
  and 3.5 s on the quiet machine before agency#1110; these times depend on the machine, the CPU less so.
- **The size of one org no longer costs more than its reads.** 2,000 teams in one org now cost about what 2,000
  teams spread over 10 orgs do, with the same views read: 940 against 950 CPU ms a pass in the table above, and
  the one org 7 to 13% above the ten in other runs; 385 against 422 ms of `refresh`.
  Before agency#1110 the one org took 2.3 times the CPU (3,540 against 1,510 ms), since each read of a team parsed
  the org's whole definition from disk. Hosting gained the same way: 50 readers of 200 teams went from 14,850 to
  6,630 CPU ms a pass.
- **What grows next is the number of signed reads.** Every pass reads every remote team, changed or not, and each
  read costs about 0.5 to 0.7 CPU ms (940 ms for 2,000 reads; 6,630 ms for 10,000 when hosting), both sides counted,
  whatever the size of the org or the view. 50 readers of 200 teams make 10,000 such reads a pass. No limit was
  found within the target; past it, this is the cost to cut, by reading fewer teams a pass or making a read cheaper.
  It is not profiled yet.
- **A node that does not answer costs one timeout, and not every pass.** It held a pass for 40 seconds before; it
  now costs 8 seconds on the passes where its wait has run out, whatever the number of its teams, and the push pass
  and the outbox no longer wait behind it, since they run on their own schedules. The outbox still spends one
  timeout on each try of a version it sends to the silent node, on its own schedule.
- **A view that did not change costs no bytes, but about the same time.** A pass where nothing changed reads no view
  bodies (it was about 8.3 MiB a pass at 2,000 teams, every pass, before agency#532), yet in the rows of the first
  table long enough to tell it takes 70 to 90% of the time of a pass where every view changed. What a read costs is
  the signed read and its checks on both sides, not the bytes.
- **Hosting many teams costs the host in proportion to its readers.** The CPU above counts the readers too, since
  they run in the same process; a host on its own spends part of it.
- **The push pass grows with the teams** (about 170 to 190 ms at 2,000 here, 140 ms before), since it reads every
  replica. The outbox costs nothing when it's empty, and deciding takes about 20 ms at most at every size.
- The home node's data directory grows with the replicas it keeps: about 9 to 11 KiB per remote team at this view
  size. Before agency#1088, the 50-node row kept twice that: the home node held 49 versions of the org (2,195 KiB)
  that member nodes had refused, since they had missed the versions before them.

These are loopback numbers on a large machine. A real link adds its latency to each read, 8 reads at a time: 2,000
teams over a 50 ms link add about 250 round trips, some 12 seconds, to a pass (it was about 100 seconds when the
reads were one after another).

The test gives every org a team on the home node, as acme has `app`, so that a member's node that hosts no team
yet reads the org's versions from a node that runs a team of it.
