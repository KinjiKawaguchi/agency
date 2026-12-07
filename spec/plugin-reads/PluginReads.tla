---------------------------- MODULE PluginReads ----------------------------
(* The reads of one plugin attachment ("When it is read, and what is kept" of "Plugins" in docs/protocol.md;          *)
(* agency#1944): however a read's task, the node's passes, the owner's attach and detach and the clock interleave, a   *)
(* read never runs the plugin within Floor of the end of the last read that ran it. Each action names the code it     *)
(* stands for, in crates/agency-core/src/plugins/:                                                                     *)
(*   List     reads.rs     start_due, `readable`: the pass lists the attachment. `verdict` is what Due says then,     *)
(*                         which the pass must not lean on once it holds the attachment                               *)
(*   Take     readings.rs  BeingRead::take: the pass holds the attachment, unless a read of it holds it               *)
(*   Decide   reads.rs     start_due, `is_due_now` once held: due starts a read's task, not due lets the attachment go *)
(*   Run      reads.rs     answer: the plugin's command runs (its describe or its read)                               *)
(*   End      reads.rs     answer returns                                                                             *)
(*   Note     reads.rs     keep_ended, under the write lock: when it ran, and how it ended while attached as it was   *)
(*                         read                                                                                       *)
(*   Release  readings.rs  BeingRead dropped as the read's task ends                                                  *)
(*   Attach   mod.rs       attach, under the write lock, and made_again: how the last read ended is forgotten, when it *)
(*                         ran is not                                                                                 *)
(*   Detach   mod.rs       detach, under the write lock, and made_again                                               *)
(*   Clock    the node's clock moves on                                                                               *)
(* Each action under the write lock is one step. The kept answer is left out: it only makes a read due later.          *)
EXTENDS Integers

CONSTANTS Floor, Every, MaxTime

(* No time noted yet. *)
NoTime == -1

VARIABLES now, attached, last, ran, held, pass, verdict, task, asRead, endedAt, floorKept

vars == <<now, attached, last, ran, held, pass, verdict, task, asRead, endedAt, floorKept>>

Times == NoTime..MaxTime

TypeOK ==
    /\ now \in 0..MaxTime
    /\ attached \in BOOLEAN
    /\ last \in Times
    /\ ran \in Times
    /\ held \in BOOLEAN
    /\ pass \in {"idle", "listed", "held"}
    /\ verdict \in BOOLEAN
    /\ task \in {"none", "started", "running", "ended", "noted"}
    /\ asRead \in BOOLEAN
    /\ endedAt \in Times
    /\ floorKept \in BOOLEAN

(* endedAt (when the plugin last stopped running) and floorKept (whether every run started Floor after the run *)
(* before it ended) are the model's own record, not the node's.                                              *)
Init ==
    /\ now = 0
    /\ attached = TRUE
    /\ last = NoTime
    /\ ran = NoTime
    /\ held = FALSE
    /\ pass = "idle"
    /\ verdict = FALSE
    /\ task = "none"
    /\ asRead = FALSE
    /\ endedAt = NoTime
    /\ floorKept = TRUE

(* is_due: attached, past the floor of the last run, and past the interval of the last read since it was attached. *)
Due ==
    /\ attached
    /\ (ran = NoTime \/ now >= ran + Floor)
    /\ (last = NoTime \/ now >= last + Every)

List ==
    /\ pass = "idle"
    /\ verdict' = Due
    /\ pass' = "listed"
    /\ UNCHANGED <<now, attached, last, ran, held, task, asRead, endedAt, floorKept>>

Take ==
    /\ pass = "listed"
    /\ IF held
       THEN pass' = "idle" /\ UNCHANGED held
       ELSE pass' = "held" /\ held' = TRUE
    /\ UNCHANGED <<now, attached, last, ran, verdict, task, asRead, endedAt, floorKept>>

Decide ==
    /\ pass = "held"
    /\ pass' = "idle"
    /\ IF Due
       THEN task' = "started" /\ asRead' = TRUE /\ UNCHANGED held
       ELSE held' = FALSE /\ UNCHANGED <<task, asRead>>
    /\ UNCHANGED <<now, attached, last, ran, verdict, endedAt, floorKept>>

Run ==
    /\ task = "started"
    /\ task' = "running"
    /\ floorKept' = (floorKept /\ (endedAt = NoTime \/ now >= endedAt + Floor))
    /\ UNCHANGED <<now, attached, last, ran, held, pass, verdict, asRead, endedAt>>

End ==
    /\ task = "running"
    /\ task' = "ended"
    /\ endedAt' = now
    /\ UNCHANGED <<now, attached, last, ran, held, pass, verdict, asRead, floorKept>>

Note ==
    /\ task = "ended"
    /\ task' = "noted"
    /\ ran' = now
    /\ last' = IF attached /\ asRead THEN now ELSE last
    /\ UNCHANGED <<now, attached, held, pass, verdict, asRead, endedAt, floorKept>>

Release ==
    /\ task = "noted"
    /\ task' = "none"
    /\ held' = FALSE
    /\ UNCHANGED <<now, attached, last, ran, pass, verdict, asRead, endedAt, floorKept>>

(* Made, or made again with other settings: a read under way no longer reads it as it is. *)
Attach ==
    /\ attached' = TRUE
    /\ last' = NoTime
    /\ asRead' = FALSE
    /\ UNCHANGED <<now, ran, held, pass, verdict, task, endedAt, floorKept>>

Detach ==
    /\ attached' = FALSE
    /\ last' = NoTime
    /\ asRead' = FALSE
    /\ UNCHANGED <<now, ran, held, pass, verdict, task, endedAt, floorKept>>

Clock ==
    /\ now < MaxTime
    /\ now' = now + 1
    /\ UNCHANGED <<attached, last, ran, held, pass, verdict, task, asRead, endedAt, floorKept>>

Next == List \/ Take \/ Decide \/ Run \/ End \/ Note \/ Release \/ Attach \/ Detach \/ Clock

Spec == Init /\ [][Next]_vars

(* No read runs the plugin within Floor of the end of the last read that ran it. *)
FloorHeld == floorKept
=============================================================================
