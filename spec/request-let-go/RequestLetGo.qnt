// The let-go of the node's filed requests (docs/protocol.md, "When a rule breaks"; crates/agency-core/src/plugins/
// rule_requests.rs): after a read, an act lets go of a request the owner answered, which its team's view no longer lists.
// A filing and a let-go run in acts that overlap (the reads of a pass run together): each act takes a snapshot of the
// record, notes the time it reads at, reads the views of the snapshot's teams without the lock, and lets go under the
// lock; a filing asks the runtime without the lock and settles its request into the record under it. Safety only.
//
// Each action names the code it stands for:
//   ask      rule_requests.rs `request`: TeamRuntime::node_ask; from then on the runtime lists the request
//   settle   rule_requests.rs `settle`, steps.rs `settled`: the request into the record with its filing time, which the
//            record writes in whole seconds (breakings/mod.rs `stamp`)
//   answer   the owner answers the request: the runtime lists it no more
//   snap     rule_requests.rs `act`: the snapshot of the record, before the lock
//   readAt   `act`: `read_at = node.now()`, at the clock's full precision
//   view     `waiting`: the view of each team of the snapshot, read or not (a team this node no longer runs, a view
//            that cannot be read)
//   letGo    `act` under the lock: `stopped_waiting` with FiledRequest::filed_at_before and Waiting::waits; a
//            request that stopped waiting leaves the record either way, counted as closed by the team while its
//            breaking is open
//   tick     the clock moves on by a tenth of a second
//
// Proved, for every interleaving within the bounds below: KeptWhileListed, a request the node filed stays in its record
// for as long as the runtime lists it. One team stands for each team (a team's requests are let go only by its own
// view); two requests, so that one puts the team in a snapshot while the other is filed; two acts; the clock runs over
// one second boundary, from 0.9 s to 1.0 s. The model reads the clock only through its second (the record's
// `second(now)`, and `filedBefore` on the second of `readAt`), so a behaviour with more tenths in a second is one of
// these with the same requests, records and views, its ticks within a second left out: more tenths add states and no
// behaviour (from 0.5 s to 1.5 s it was 11,770,629 distinct states, with the same coverage; agency#3759). Assumed: each
// step under the lock is atomic; a view lists every request asked of the runtime and not answered by the time it is
// read; the clock does not go back.
module RequestLetGo {
  pure val REQUESTS = Set("r1", "r2")
  pure val ACTS = Set("a1", "a2")
  pure val START = 9
  pure val MAX_TIME = 10

  // The record writes a time in whole seconds.
  pure def second(tenths: int): int = tenths / 10

  // FiledRequest::filed_at_before: filed before the second of the read, at the record's precision.
  pure def filedBefore(filedSecond: int, readAt: int): bool = filedSecond < second(readAt)

  var now: int
  // The runtime's side: the requests asked of it, and those the owner answered.
  var asked: Set[str]
  var answered: Set[str]
  // The node's record: each filed request and the second it was filed in.
  var record: str -> int
  // Ghost: the requests ever settled into the record.
  var settled: Set[str]
  // Each act: where it is ("snap", "readAt", "view", "lock"), the requests of its snapshot, the time it read at, whether
  // the team's view was read, and the requests that view listed.
  var pc: str -> str
  var snapIds: str -> Set[str]
  var readAt: str -> int
  var teamRead: str -> bool
  var viewIds: str -> Set[str]

  action init = all {
    now' = START,
    asked' = Set(),
    answered' = Set(),
    record' = Map(),
    settled' = Set(),
    pc' = ACTS.mapBy(_ => "snap"),
    snapIds' = ACTS.mapBy(_ => Set()),
    readAt' = ACTS.mapBy(_ => START),
    teamRead' = ACTS.mapBy(_ => false),
    viewIds' = ACTS.mapBy(_ => Set()),
  }

  action keepActs = all {
    pc' = pc, snapIds' = snapIds, readAt' = readAt, teamRead' = teamRead, viewIds' = viewIds,
  }

  action ask(r) = all {
    not(asked.contains(r)),
    asked' = asked.union(Set(r)),
    now' = now, answered' = answered, record' = record, settled' = settled,
    keepActs,
  }

  action settle(r) = all {
    asked.contains(r),
    not(settled.contains(r)),
    record' = record.put(r, second(now)),
    settled' = settled.union(Set(r)),
    now' = now, asked' = asked, answered' = answered,
    keepActs,
  }

  action answer(r) = all {
    asked.contains(r),
    not(answered.contains(r)),
    answered' = answered.union(Set(r)),
    now' = now, asked' = asked, record' = record, settled' = settled,
    keepActs,
  }

  action tick = all {
    now < MAX_TIME,
    now' = now + 1,
    asked' = asked, answered' = answered, record' = record, settled' = settled,
    keepActs,
  }

  action keepRuntime = all {
    now' = now, asked' = asked, answered' = answered, record' = record, settled' = settled,
  }

  action snap(a) = all {
    pc.get(a) == "snap",
    snapIds' = snapIds.set(a, record.keys()),
    pc' = pc.set(a, "readAt"),
    readAt' = readAt, teamRead' = teamRead, viewIds' = viewIds,
    keepRuntime,
  }

  action noteReadAt(a) = all {
    pc.get(a) == "readAt",
    readAt' = readAt.set(a, now),
    pc' = pc.set(a, "view"),
    snapIds' = snapIds, teamRead' = teamRead, viewIds' = viewIds,
    keepRuntime,
  }

  // The team is read only when the snapshot has a request of it, and its view may fail.
  action view(a) = all {
    pc.get(a) == "view",
    nondet isRead = Set(true, false).oneOf()
    val read = isRead and snapIds.get(a) != Set()
    all {
      teamRead' = teamRead.set(a, read),
      viewIds' = viewIds.set(a, if (read) asked.exclude(answered) else Set()),
    },
    pc' = pc.set(a, "lock"),
    snapIds' = snapIds, readAt' = readAt,
    keepRuntime,
  }

  // Waiting::waits: a request waits unless its team's view was read in this act and does not list it.
  def waits(a, r) = not(teamRead.get(a)) or viewIds.get(a).contains(r)

  def isGone(a, r) = filedBefore(record.get(r), readAt.get(a)) and not(waits(a, r))

  action letGo(a) = all {
    pc.get(a) == "lock",
    record' = record.keys().filter(r => not(isGone(a, r))).mapBy(r => record.get(r)),
    pc' = pc.set(a, "snap"),
    snapIds' = snapIds, readAt' = readAt, teamRead' = teamRead, viewIds' = viewIds,
    now' = now, asked' = asked, answered' = answered, settled' = settled,
  }

  action step = any {
    nondet r = REQUESTS.oneOf()
    any { ask(r), settle(r), answer(r) },
    nondet a = ACTS.oneOf()
    any { snap(a), noteReadAt(a), view(a), letGo(a) },
    tick,
  }

  // A request the node filed stays in its record for as long as the runtime lists it.
  val KeptWhileListed = settled.forall(r =>
    (asked.contains(r) and not(answered.contains(r))) implies record.keys().contains(r))
  val TypeOK = record.keys().subseteq(REQUESTS) and settled.subseteq(asked)
}
