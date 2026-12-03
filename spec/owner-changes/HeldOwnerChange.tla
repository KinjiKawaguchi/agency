--------------------------- MODULE HeldOwnerChange ---------------------------
(***************************************************************************)
(* The owner's change to the org's definition, held for the root's         *)
(* signature (docs/protocol.md, "Pending root changes"): the owner's app   *)
(* asks, the root's node holds the change, `agency root-sign` signs it and *)
(* the version is published, or the change is dropped.                     *)
(*                                                                         *)
(* One unit's weekly budget stands for every owner change: a change says   *)
(* what the budget becomes (a number, or None to take it away). The checks *)
(* of aims and targets have the same shape: the change must change         *)
(* something, on a unit or a team that is there.                           *)
(*                                                                         *)
(* Names in this model, and what they are in the code:                     *)
(*   versions       the org's signed versions on the root's node           *)
(*                  (`orgs::publish`, `Store::load_org_version`); two      *)
(*                  versions are the same document when their records are  *)
(*                  equal, as two digests are                              *)
(*   held[h]        a `PendingRootChange` of `pending_root.rs`, by its     *)
(*                  handle `id`: "waiting" before `settle` gave it a       *)
(*                  `signed_version`, "signed" after, "gone" once          *)
(*                  `remove_pending_root` took it away                     *)
(*   held[h].mark   its `signing`: the number and the document of the      *)
(*                  version a run is about to publish it in                *)
(*   SignedByMark   `PendingRootChange::signed_in` reading the mark: the   *)
(*                  store keeps that version with that digest              *)
(*   Waiting        `pending_root::waiting`                                *)
(*   req[r]         one call of `owner_changes::request` (a route of the   *)
(*                  owner's app, or a repeat of it)                        *)
(*   RequestCheck   its checks against the definition now, and its read   *)
(*                  of `waiting` for the same change and for the count     *)
(*   RequestHold    `pending_root::hold`: the limit, and the new file      *)
(*   MostHeld       `MOST_HELD_AIMS_PER_ORG` (10 in the code)              *)
(*   run            one `pending_root::sign_held`: `run_signatures` signs  *)
(*                  the listed changes in memory, then for each one the    *)
(*                  mark is written, the version published                 *)
(*                  (`orgs::publish`) and the change settled (`settle`);   *)
(*                  then the dropped ones are removed                      *)
(*   MostPerPrompt  `MOST_PER_PROMPT`                                      *)
(*   lock           `orgs::hold_versions`: held by a request from its      *)
(*                  check to its hold, by a run, and by a command          *)
(*   Cli...         a command of the root's node (`agency unit-budget`,    *)
(*                  a unit removed or added), through `orgs::amend`        *)
(*   AtOnce         a root key that asks for no presence (`must_hold`      *)
(*                  false): the request signs at once (`amend_with_held`)  *)
(*   Refuse, Expire `agency root-sign --refuse`, and `waiting` dropping a  *)
(*                  change older than `PENDING_ROOT_DAYS`                  *)
(*   Crash          the node stops: what is in memory is lost (the         *)
(*                  requests, the run, the lock), the files stay           *)
(*   peer           how many versions another node of the org took from    *)
(*                  the root's node's outbox, in order (catch-up)          *)
(*   listed         the handles the owner listed in some run: a ghost      *)
(*                  variable, for the first property                       *)
(*                                                                         *)
(* What it leaves out: the signature bytes and the presence prompt (a      *)
(* version is the root's or it is not), the words of the prompt, the 5     *)
(* held changes of an account (joins and devices: they take the same       *)
(* lock and are signed by the same run), several orgs and units, time (an  *)
(* expiry may come at any moment), and the client (only what the node      *)
(* keeps is modelled, not what the app is answered).                       *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
    Budgets,          \* the budgets a change may set
    Handles,          \* the handles the node may give, 1..N in the order they come
    Requesters,       \* calls of the owner's routes that may run at once
    MostHeld,         \* MOST_HELD_AIMS_PER_ORG, scaled down
    MostPerPrompt,    \* MOST_PER_PROMPT
    MaxVersions,      \* bound on the versions, for TLC
    RootAsksPresence  \* the root key asks for presence: changes are held

(* No budget: a change to None takes the budget away. Budgets are whole dollars above 0. *)
None == 0
Changes == Budgets \cup {None}
(* `from` is the held change a version carries, or 0 for one made otherwise: the first version, a command, a request
   signed at once. *)
Version == [budget: Changes, unit: BOOLEAN, from: Handles \cup {0}, signer: {"root", "other"}]
First == [budget |-> None, unit |-> TRUE, from |-> 0, signer |-> "root"]
(* No mark: `at` 0 names no version. *)
NoMark == [at |-> 0, doc |-> First]

VARIABLES versions, held, req, run, lock, peer, listed

vars == <<versions, held, req, run, lock, peer, listed>>

Last == versions[Len(versions)]

(* A change can be made on version v: its unit is there and it changes the budget (a set to the budget the unit has,
   or a clear of a unit with none, is refused as a repeat, 409). The same checks run at the request and at signing. *)
Applies(c, v) == v.unit /\ v.budget # c

(* The store keeps the version the mark names, and it is the document the mark was written for. *)
SignedByMark(h) ==
    LET m == held[h].mark
    IN m.at \in 1..Len(versions) /\ versions[m.at] = m.doc

Waiting == {h \in Handles : held[h].state = "waiting" /\ ~SignedByMark(h)}

(* The handles of a set in the order they came. *)
RECURSIVE Ordered(_)
Ordered(S) ==
    IF S = {} THEN <<>>
    ELSE LET first == CHOOSE h \in S : \A o \in S : h <= o
         IN <<first>> \o Ordered(S \ {first})

(* run_signatures: each listed change, in order, checked again against the version before it and signed, or dropped. *)
RECURSIVE SignFrom(_, _)
SignFrom(doc, hs) ==
    IF hs = <<>> THEN [todo |-> <<>>, dropped |-> {}]
    ELSE LET h == Head(hs)
             c == held[h].change
         IN IF Applies(c, doc)
            THEN LET next == [budget |-> c, unit |-> doc.unit, from |-> h, signer |-> "root"]
                     rest == SignFrom(next, Tail(hs))
                 IN [todo |-> <<[h |-> h, doc |-> next, step |-> "mark"]>> \o rest.todo,
                     dropped |-> rest.dropped]
            ELSE LET rest == SignFrom(doc, Tail(hs))
                 IN [todo |-> rest.todo, dropped |-> rest.dropped \cup {h}]

IdleRun == [pc |-> "idle", todo |-> <<>>, dropped |-> {}]
IdleReq == [pc |-> "idle", change |-> None, same |-> FALSE, count |-> 0]

Init ==
    /\ versions = <<First>>
    /\ held = [h \in Handles |-> [state |-> "unused", change |-> None, mark |-> NoMark]]
    /\ req = [r \in Requesters |-> IdleReq]
    /\ run = IdleRun
    /\ lock = "free"
    /\ peer = 1
    /\ listed = {}

----------------------------------------------------------------------------
(* The owner's request. *)

(* With a root key that asks for nothing, the request signs at once, under the lock. *)
AtOnce(r, c) ==
    /\ ~RootAsksPresence
    /\ req[r].pc = "idle"
    /\ lock = "free"
    /\ Applies(c, Last)
    /\ versions' = Append(versions, [budget |-> c, unit |-> Last.unit, from |-> 0, signer |-> "root"])
    /\ UNCHANGED <<held, req, run, lock, peer, listed>>

(* The lock is taken, then the checks against the version now, and the read of what waits: the same change, and how
   many. *)
RequestCheck(r, c) ==
    /\ RootAsksPresence
    /\ req[r].pc = "idle"
    /\ lock = "free"
    /\ Applies(c, Last)
    /\ lock' = r
    /\ req' = [req EXCEPT ![r] = [pc |-> "checked", change |-> c,
                                  same |-> \E h \in Waiting : held[h].change = c,
                                  count |-> Cardinality(Waiting)]]
    /\ UNCHANGED <<versions, held, run, peer, listed>>

(* hold: the same change answers its handle; past the limit it is refused; else a new handle is kept. The lock is
   given back. *)
RequestHold(r) ==
    /\ req[r].pc = "checked"
    /\ req' = [req EXCEPT ![r] = IdleReq]
    /\ lock' = "free"
    /\ IF req[r].same \/ req[r].count >= MostHeld
       THEN UNCHANGED held
       ELSE \E h \in Handles :
              /\ held[h].state = "unused"
              /\ \A o \in Handles : o < h => held[o].state # "unused"
              /\ held' = [held EXCEPT ![h] = [state |-> "waiting", change |-> req[r].change, mark |-> NoMark]]
    /\ UNCHANGED <<versions, run, peer, listed>>

----------------------------------------------------------------------------
(* agency root-sign. *)

(* The owner lists some waiting changes, at most MostPerPrompt, and the root key signs them in one run, under the lock. *)
RunSign(S) ==
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ S # {}
    /\ S \subseteq Waiting
    /\ Cardinality(S) <= MostPerPrompt
    /\ LET signed == SignFrom(Last, Ordered(S))
       IN run' = [pc |-> "publishing", todo |-> signed.todo, dropped |-> signed.dropped]
    /\ lock' = "run"
    /\ listed' = listed \cup S
    /\ UNCHANGED <<versions, held, req, peer>>

Next1 == Head(run.todo)

(* The held change is marked with the version it is about to be published in. *)
RunMark ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "mark"
    /\ held' = [held EXCEPT ![Next1.h].mark = [at |-> Len(versions) + 1, doc |-> Next1.doc]]
    /\ run' = [run EXCEPT !.todo = <<[Next1 EXCEPT !.step = "publish"]>> \o Tail(run.todo)]
    /\ UNCHANGED <<versions, req, lock, peer, listed>>

(* orgs::publish of the signed version. *)
RunPublish ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "publish"
    /\ versions' = Append(versions, Next1.doc)
    /\ run' = [run EXCEPT !.todo = <<[Next1 EXCEPT !.step = "settle"]>> \o Tail(run.todo)]
    /\ UNCHANGED <<held, req, lock, peer, listed>>

(* settle(Some(version)): the held change is marked signed. *)
RunSettle ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "settle"
    /\ held' = [held EXCEPT ![Next1.h].state = "signed"]
    /\ run' = [run EXCEPT !.todo = Tail(run.todo)]
    /\ UNCHANGED <<versions, req, lock, peer, listed>>

(* settle(None) for each dropped change, and the run ends. *)
RunEnd ==
    /\ run.pc = "publishing"
    /\ run.todo = <<>>
    /\ held' = [h \in Handles |-> IF h \in run.dropped THEN [held[h] EXCEPT !.state = "gone"] ELSE held[h]]
    /\ run' = IdleRun
    /\ lock' = "free"
    /\ UNCHANGED <<versions, req, peer, listed>>

----------------------------------------------------------------------------
(* What else happens on the root's node. *)

CliBudget(c) ==
    /\ lock = "free"
    /\ Applies(c, Last)
    /\ versions' = Append(versions, [budget |-> c, unit |-> TRUE, from |-> 0, signer |-> "root"])
    /\ UNCHANGED <<held, req, run, lock, peer, listed>>

CliUnit ==
    /\ lock = "free"
    /\ versions' = Append(versions, [budget |-> None, unit |-> ~Last.unit, from |-> 0, signer |-> "root"])
    /\ UNCHANGED <<held, req, run, lock, peer, listed>>

Refuse(h) ==
    /\ h \in Waiting
    /\ held' = [held EXCEPT ![h].state = "gone"]
    /\ UNCHANGED <<versions, req, run, lock, peer, listed>>

Expire(h) ==
    /\ held[h].state \in {"waiting", "signed"}
    /\ held' = [held EXCEPT ![h].state = "gone"]
    /\ UNCHANGED <<versions, req, run, lock, peer, listed>>

(* The node stops: the requests and the run in memory are lost, and so is the lock; the files stay. *)
Crash ==
    /\ \/ run.pc # "idle"
       \/ \E r \in Requesters : req[r].pc # "idle"
    /\ req' = [r \in Requesters |-> IdleReq]
    /\ run' = IdleRun
    /\ lock' = "free"
    /\ UNCHANGED <<versions, held, peer, listed>>

(* Another node takes the next version from the outbox; it takes a version only after the one before, and only the
   root's. *)
Deliver ==
    /\ peer < Len(versions)
    /\ versions[peer + 1].signer = "root"
    /\ peer' = peer + 1
    /\ UNCHANGED <<versions, held, req, run, lock, listed>>

Next ==
    \/ \E r \in Requesters, c \in Changes : AtOnce(r, c) \/ RequestCheck(r, c)
    \/ \E r \in Requesters : RequestHold(r)
    \/ \E S \in SUBSET Handles : RunSign(S)
    \/ RunMark \/ RunPublish \/ RunSettle \/ RunEnd
    \/ \E c \in Changes : CliBudget(c)
    \/ CliUnit
    \/ \E h \in Handles : Refuse(h) \/ Expire(h)
    \/ Crash
    \/ Deliver

Spec == Init /\ [][Next]_vars

Bounded == Len(versions) <= MaxVersions

(* The calls of the routes are alike: TLC checks one order of them. *)
RequesterSymmetry == Permutations(Requesters)

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ \A i \in 1..Len(versions) : versions[i] \in Version
    /\ \A h \in Handles :
         /\ held[h].state \in {"unused", "waiting", "signed", "gone"}
         /\ held[h].change \in Changes
         /\ held[h].mark.at \in 0..(MaxVersions + 1)
    /\ lock \in {"free", "run"} \cup Requesters
    /\ peer \in 1..Len(versions)

(* Nothing is applied without the root's signature: every version the root's node or another node holds is the
   root's, and a held change is in a version only after the owner listed it in a run of `agency root-sign`. *)
OnlyTheRootApplies ==
    /\ \A i \in 1..Len(versions) : versions[i].signer = "root"
    /\ \A i \in 1..Len(versions) : versions[i].from \in Handles => versions[i].from \in listed

(* A held change is applied in one version at most: a repeat answered with its handle, a run that stopped before it
   settled, and a run of the same list again do not apply it twice. *)
AppliedOnce ==
    \A h \in Handles : Cardinality({i \in 1..Len(versions) : versions[i].from = h}) <= 1

(* A repeat of a request answers the handle of the change that waits: two waiting changes never say the same. *)
OneHandlePerChange ==
    \A h, o \in Waiting : h # o => held[h].change # held[o].change

(* The limit holds: at most MostHeld changes of the owner's app wait at once. *)
LimitHolds == Cardinality(Waiting) <= MostHeld

(* Checked again at signing: a held change is signed only onto a version whose unit is there and where it changes
   something, so a change whose unit is gone is dropped, never signed. *)
RecheckedAtSigning ==
    \A i \in 2..Len(versions) :
        versions[i].from \in Handles =>
            /\ versions[i - 1].unit
            /\ versions[i - 1].budget # versions[i].budget

=============================================================================
