------------------------- MODULE Disconnect -------------------------
EXTENDS Naturals, FiniteSets, TLC
\* Distinct values stand for sets/revisions; unknown is never empty.
Empty == [decisions |-> "empty", messages |-> "empty", drafts |-> "empty", revision |-> "empty"]
Snapshots == {Empty,
    [Empty EXCEPT !.decisions = "kept"], [Empty EXCEPT !.decisions = "unknown"],
    [Empty EXCEPT !.messages = "kept"], [Empty EXCEPT !.messages = "unknown"],
    [Empty EXCEPT !.drafts = "kept"], [Empty EXCEPT !.drafts = "unknown"],
    [Empty EXCEPT !.messages = "other"], [Empty EXCEPT !.revision = "other", !.messages = "kept"]}
VerifiedEmpty(s) == s.decisions = "empty" /\ s.messages = "empty" /\ s.drafts = "empty"
None == [decisions |-> "none", messages |-> "none", drafts |-> "none", revision |-> "none"]
VARIABLES turn, phase, pending, previous, shown, snapshot, consented, fresh
vars == <<turn, phase, pending, previous, shown, snapshot, consented, fresh>>
Init == /\ turn = 0 /\ phase = "idle" /\ pending = {}
        /\ previous = [i \in 1..3 |-> None] /\ shown = None
        /\ snapshot = Empty /\ consented = TRUE /\ fresh = TRUE
Begin == /\ phase \in {"idle", "confirm"} /\ turn < 3
         /\ turn' = turn + 1 /\ phase' = "checking"
         /\ pending' = pending \cup {turn + 1}
         /\ previous' = [previous EXCEPT ![turn + 1] = shown]
         /\ UNCHANGED <<shown, snapshot, consented, fresh>>
Cancel == /\ phase \in {"checking", "confirm"} /\ turn < 3
          /\ turn' = turn + 1 /\ phase' = "idle" /\ shown' = None
          /\ UNCHANGED <<pending, previous, snapshot, consented, fresh>>
Change == /\ phase # "left" /\ snapshot' \in Snapshots
          /\ UNCHANGED <<turn, phase, pending, previous, shown, consented, fresh>>
Finish(ticket) ==
    /\ ticket \in pending
    /\ pending' = pending \ {ticket}
    /\ LET valid == ticket = turn /\ phase = "checking"
           allowed == VerifiedEmpty(snapshot) \/
                      (previous[ticket] # None /\ previous[ticket] = snapshot)
       IN IF valid
          THEN /\ phase' = IF allowed THEN "left" ELSE "confirm"
               /\ shown' = IF allowed THEN shown ELSE snapshot
               /\ consented' = (consented /\ (allowed =>
                    (snapshot.decisions = "empty" /\ snapshot.messages = "empty" /\ snapshot.drafts = "empty") \/
                    (previous[ticket] # None /\ previous[ticket] = snapshot)))
               /\ fresh' = (fresh /\ (ticket = turn /\ phase = "checking"))
          ELSE UNCHANGED <<phase, shown, consented, fresh>>
    /\ UNCHANGED <<turn, previous, snapshot>>
Next == Begin \/ Cancel \/ Change \/ (\E ticket \in 1..3: Finish(ticket))
Spec == Init /\ [][Next]_vars
TypeOK == /\ turn \in 0..3 /\ phase \in {"idle", "checking", "confirm", "left"}
          /\ pending \subseteq 1..3 /\ previous \in [1..3 -> Snapshots \cup {None}]
          /\ shown \in Snapshots \cup {None} /\ snapshot \in Snapshots
          /\ consented \in BOOLEAN /\ fresh \in BOOLEAN
NoUnconfirmedLoss == consented
NoStaleInspection == fresh
=====================================================================
