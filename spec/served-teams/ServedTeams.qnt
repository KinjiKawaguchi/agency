// The teams one node serves while versions of its org arrive (agency#4219): versions come by push, by the pull every
// 30 s and by catch-up, in any order and more than once; the node keeps a version only as the next of the one it keeps,
// and only when the check takes it; and a team is served, at every read, from the version the node keeps then.
// Safety only.
//
// Names in this model, and what they are in the code:
//   kept          the version `Store::load_org_shared` answers: the current version of `orgs/receive.rs`
//   history       the versions kept, oldest first (`Store::load_org_version`)
//   placed[v]     the teams version v places on this node's origin (`served_teams::Local::is_here` over
//                 `OrgDefinition::teams`)
//   refused       the versions the check refuses (`verify_successor`, an arming delegated version, a wrong `prev`)
//   held          the teams a change held for the root's signature places here (`pending_root.rs`): never kept
//   sent          versions on their way: a push, the pull, a catch-up (`versions?after=`)
//   receive(v)    `orgs::receive` / the pull / `orgs::sign`: keeps v when it is the next version and is taken
//   serve(t)      a read of team t (`Node::hosted` -> `served_teams::work_out` over the kept version): it takes an
//                 envelope, a message, a runtime call for t
//   restart       a crash and a start: nothing in memory decides what is served, so the kept version alone remains
//   servedAt      ghost: each team served, with the version kept when it was
module ServedTeams {
  pure val VERSIONS = Set(1, 2, 3)
  pure val TEAMS = Set("t1", "t2")

  var kept: int
  var history: List[int]
  var placed: int -> Set[str]
  var refused: Set[int]
  var held: Set[str]
  var sent: Set[int]
  var servedAt: Set[(str, int)]

  action init = all {
    nondet places = VERSIONS.setOfMaps(TEAMS.powerset()).oneOf()
    nondet bad = VERSIONS.powerset().oneOf()
    nondet heldHere = TEAMS.powerset().oneOf()
    all {
      placed' = places,
      refused' = bad,
      held' = heldHere,
      kept' = 0,
      history' = List(),
      sent' = Set(),
      servedAt' = Set(),
    },
  }

  action unchangedBut(k, h, s, w) = all {
    kept' = k,
    history' = h,
    sent' = s,
    servedAt' = w,
    placed' = placed,
    refused' = refused,
    held' = held,
  }

  // A version arrives: by push, by the pull, or as a catch-up. The same one may arrive again.
  action send(v) = unchangedBut(kept, history, sent.union(Set(v)), servedAt)

  // The node takes a version that arrived: only the next one, and only when the check takes it. An older one, the same
  // one again, a gap, or a refused one changes nothing (taken already, conflict, or refused).
  action receive(v) = all {
    sent.contains(v),
    if (v == kept + 1 and not(refused.contains(v)))
      unchangedBut(v, history.append(v), sent, servedAt)
    else
      unchangedBut(kept, history, sent, servedAt),
  }

  // A read of team t serves it only when the version kept now places it here.
  action serve(t) = all {
    kept > 0,
    placed.get(kept).contains(t),
    unchangedBut(kept, history, sent, servedAt.union(Set((t, kept)))),
  }

  // A crash and a start: what is kept stays, and nothing else decided what was served.
  action restart = unchangedBut(kept, history, sent, servedAt)

  action step = any {
    nondet v = VERSIONS.oneOf()
    any { send(v), receive(v) },
    nondet t = TEAMS.oneOf()
    serve(t),
    restart,
  }

  // A team is served only from a version that was kept, and that version places it here: never from a refused version,
  // a held change, or a version that is not the node's yet.
  val ServesOnlyWhatAKeptVersionPlaces = servedAt.forall(((t, v)) =>
    v >= 1 and v <= kept and placed.get(v).contains(t) and not(refused.contains(v)))
  // Versions are kept in order, each once: the history is 1, 2, ..., kept.
  val KeptInOrder = history.length() == kept and history.indices().forall(i => history[i] == i + 1)
  // No refused version is kept, and a catch-up stops at the first one: nothing after it is kept either.
  val NothingRefusedIsKept = VERSIONS.forall(v => refused.contains(v) implies kept < v)
}
