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
VARIABLES writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent
vars == <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
Stores == {"messages", "drafts"}
Init == /\ writers = {} /\ closed = FALSE
        /\ pendingCleanup = Stores /\ disk = Stores /\ reopened = FALSE /\ journal = FALSE /\ intent = FALSE
        /\ turn = 0 /\ phase = "idle" /\ pending = {}
        /\ previous = [i \in 1..3 |-> None] /\ shown = None
        /\ snapshot = Empty /\ consented = TRUE /\ fresh = TRUE
Begin == /\ phase \in {"idle", "confirm"} /\ turn < 3
         /\ turn' = turn + 1 /\ phase' = "checking"
         /\ pending' = pending \cup {turn + 1}
         /\ previous' = [previous EXCEPT ![turn + 1] = shown]
         /\ UNCHANGED <<writers, closed, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
Cancel == /\ phase \in {"checking", "confirm"} /\ turn < 3
          /\ turn' = turn + 1 /\ phase' = "idle" /\ shown' = None
          /\ UNCHANGED <<writers, closed, pending, previous, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
Change == /\ phase # "left" /\ snapshot' \in Snapshots
          /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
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
          ELSE UNCHANGED <<writers, closed, phase, shown, consented, fresh>>
    /\ UNCHANGED <<writers, closed, turn, previous, snapshot, pendingCleanup, disk, reopened, journal, intent>>
Retire(kind) == /\ phase = "left" /\ journal /\ kind \in pendingCleanup
                /\ pendingCleanup' = pendingCleanup \ {kind}
                /\ disk' = disk \ {kind}
                /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, reopened, journal, intent>>
Reopen == /\ phase = "left" /\ pendingCleanup = {} /\ ~journal /\ ~reopened
          /\ reopened' = TRUE
          /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, journal, intent>>
Persist == /\ phase = "left" /\ ~intent /\ closed /\ writers = {}
           /\ journal' = TRUE /\ intent' = TRUE
           /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened>>
Complete == /\ phase = "left" /\ journal /\ pendingCleanup = {}
            /\ journal' = FALSE
            /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, intent>>
Restart == /\ phase = "left" /\ intent
           /\ pendingCleanup' = IF journal THEN Stores ELSE {}
           /\ reopened' = FALSE
           /\ UNCHANGED <<writers, closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, disk, journal, intent>>
StartWrite(kind) == /\ phase # "left" /\ ~closed /\ kind \in Stores
                    /\ writers' = writers \cup {kind}
                    /\ UNCHANGED <<closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
FinishWrite(kind) == /\ kind \in writers
                     /\ writers' = writers \ {kind} /\ disk' = disk \cup {kind}
                     /\ UNCHANGED <<closed, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, reopened, journal, intent>>
CloseWriters == /\ phase = "left" /\ ~closed /\ closed' = TRUE
                /\ UNCHANGED <<writers, turn, phase, pending, previous, shown, snapshot, consented, fresh, pendingCleanup, disk, reopened, journal, intent>>
Next == CloseWriters \/ (\E kind \in Stores: StartWrite(kind) \/ FinishWrite(kind)) \/ Persist \/ Complete \/ Restart \/ Reopen \/ (\E kind \in Stores: Retire(kind)) \/ Begin \/ Cancel \/ Change \/ (\E ticket \in 1..3: Finish(ticket))
Spec == Init /\ [][Next]_vars
TypeOK == /\ closed \in BOOLEAN /\ writers \subseteq Stores
          /\ journal \in BOOLEAN /\ intent \in BOOLEAN
          /\ pendingCleanup \subseteq Stores /\ disk \subseteq Stores /\ reopened \in BOOLEAN
          /\ turn \in 0..3 /\ phase \in {"idle", "checking", "confirm", "left"}
          /\ pending \subseteq 1..3 /\ previous \in [1..3 -> Snapshots \cup {None}]
          /\ shown \in Snapshots \cup {None} /\ snapshot \in Snapshots
          /\ consented \in BOOLEAN /\ fresh \in BOOLEAN
NoUnconfirmedLoss == consented
NoStaleInspection == fresh
NoWriterAfterRetirement == intent => (closed /\ writers = {})
NoReopenBeforeDiscard == reopened => disk = {}
=====================================================================
