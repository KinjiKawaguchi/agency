----------------------------- MODULE DraftEditor -----------------------------
EXTENDS Integers, TLC

VARIABLES revision, field, latest, phase, ticket, pending, flight, failed,
          signed, closed, frozen, badClear, everStale
vars == <<revision, field, latest, phase, ticket, pending, flight, failed,
          signed, closed, frozen, badClear, everStale>>
View == <<revision, field, failed>>
Texts == {"", "new"}

Init == /\ revision = 0 /\ field = "" /\ latest = ""
        /\ phase = "read" /\ ticket = "unknown" /\ pending = FALSE
        /\ flight = [revision |-> 0, text |-> ""] /\ failed = FALSE
        /\ signed = -1 /\ closed = FALSE /\ frozen = <<0, "", FALSE>>
        /\ badClear = FALSE /\ everStale = FALSE

Edit(text) ==
    /\ ~closed /\ revision < 3 /\ text # field
    /\ revision' = revision + 1 /\ field' = text /\ latest' = text
    /\ pending' = TRUE
    /\ UNCHANGED <<phase, ticket, flight, failed, signed, closed, frozen, badClear, everStale>>

ReadDone ==
    /\ ~closed /\ phase = "read"
    /\ field' = IF revision = 0 THEN "stored" ELSE field
    /\ phase' = "idle" /\ ticket' = "valid"
    /\ UNCHANGED <<revision, latest, pending, flight, failed, signed, closed, frozen, badClear, everStale>>

ReadFails ==
    /\ ~closed /\ phase = "read"
    /\ phase' = "idle"
    /\ UNCHANGED <<revision, field, latest, ticket, pending, flight, failed, signed,
                   closed, frozen, badClear, everStale>>

StartSave ==
    /\ ~closed /\ phase = "idle" /\ pending
    /\ ticket # "stale"
    /\ phase' = IF ticket = "unknown" THEN "retry-read" ELSE "write"
    /\ flight' = [revision |-> revision, text |-> field]
    /\ pending' = FALSE
    /\ UNCHANGED <<revision, field, latest, ticket, failed, signed, closed, frozen, badClear, everStale>>

RetryRead ==
    /\ ~closed /\ phase = "retry-read"
    /\ phase' = "write" /\ ticket' = "valid"
    /\ UNCHANGED <<revision, field, latest, pending, flight, failed, signed,
                   closed, frozen, badClear, everStale>>

SaveDone ==
    /\ ~closed /\ phase = "write"
    /\ LET clear == revision = flight.revision
       IN /\ failed' = IF clear THEN FALSE ELSE failed
          /\ badClear' = (badClear \/ (failed /\ clear /\ revision # flight.revision))
    /\ phase' = "idle"
    /\ UNCHANGED <<revision, field, latest, ticket, pending, flight, signed, closed, frozen, everStale>>

SaveFails ==
    /\ ~closed /\ phase \in {"write", "retry-read"}
    /\ failed' = TRUE /\ phase' = "idle"
    /\ UNCHANGED <<revision, field, latest, ticket, pending, flight, signed,
                   closed, frozen, badClear, everStale>>

SaveStale ==
    /\ ~closed /\ phase = "write"
    /\ failed' = TRUE /\ phase' = "idle" /\ ticket' = "stale" /\ everStale' = TRUE
    /\ UNCHANGED <<revision, field, latest, pending, flight, signed, closed, frozen, badClear>>

Sign ==
    /\ ~closed /\ field # "" /\ signed = -1
    /\ signed' = revision
    /\ UNCHANGED <<revision, field, latest, phase, ticket, pending, flight, failed,
                   closed, frozen, badClear, everStale>>

Kept ==
    /\ ~closed /\ signed # -1 /\ revision < 3
    /\ LET clear == revision = signed
       IN /\ field' = IF clear THEN "" ELSE field
          /\ revision' = revision + IF clear THEN 1 ELSE 0
          /\ latest' = IF revision = signed THEN "" ELSE latest
          /\ pending' = (pending \/ clear)
    /\ signed' = -1
    /\ UNCHANGED <<phase, ticket, flight, failed, closed, frozen, badClear, everStale>>

Close ==
    /\ ~closed /\ closed' = TRUE /\ frozen' = View
    /\ UNCHANGED <<revision, field, latest, phase, ticket, pending, flight, failed, signed, badClear, everStale>>

Next == (\E text \in Texts : Edit(text)) \/ ReadDone \/ ReadFails \/ StartSave
        \/ RetryRead \/ SaveDone \/ SaveFails \/ SaveStale \/ Sign \/ Kept \/ Close
Spec == Init /\ [][Next]_vars

TypeOK == /\ revision \in 0..3 /\ field \in Texts \cup {"stored"}
          /\ latest \in Texts /\ phase \in {"read", "idle", "retry-read", "write"}
          /\ ticket \in {"unknown", "valid", "stale"}
          /\ pending \in BOOLEAN /\ failed \in BOOLEAN /\ signed \in {-1, 0, 1, 2, 3}
          /\ closed \in BOOLEAN /\ badClear \in BOOLEAN /\ everStale \in BOOLEAN
EditsWin == revision > 0 => field = latest
ClosedViewStays == closed => View = frozen
OnlyCurrentSaveClearsFailure == ~badClear
StaleNeverReadsAgain == everStale => phase # "retry-read"
=============================================================================
