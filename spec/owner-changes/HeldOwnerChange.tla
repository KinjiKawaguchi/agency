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
(*   listed         the handles the owner listed in some run: a ghost      *)
(*                  variable, for the first property                       *)
(*   approval[a]    an approval one of the owner's devices signed          *)
(*                  (`HeldApproval`, agency#2794): the handle it names and *)
(*                  the number of the newest version it binds (`after`);   *)
(*                  `h` 0 before the device made it                        *)
(*   held[h].used   the one-time ids of the approvals spent on the change  *)
(*                  (`PendingRootChange::approvals`), written with its     *)
(*                  mark in one write (`pending_root::publish_run`)        *)
(*   Approve        one `held_approvals::approve`: under the lock, the     *)
(*                  checks of `check_held_approval` (the handle waits, the *)
(*                  approval binds the newest version, is unspent, and its *)
(*                  device is listed in the newest version) and a run of   *)
(*                  that one change                                        *)
(*   Version.dev    whether the newest version lists the approving device  *)
(*   CliRevoke      a version that removes the device (a command, or a     *)
(*                  held change that removes it, as `RunSign` would)       *)
(*   Version.via    the approval a version was signed on, or 0: a ghost    *)
(*   draft[d]       an approval of a draft one of the owner's devices      *)
(*                  signed (`RootApproval`, agency#4220): the budget the   *)
(*                  draft makes and the number of the newest version it    *)
(*                  binds (`after`); `made` FALSE before the device made it *)
(*   spent          the approvals of drafts spent (`draft-approvals.json`, *)
(*                  `draft_approvals::approve`, keyed by `once`)           *)
(*   ApproveDraft   one `draft_approvals::approve`: under the lock, the    *)
(*                  draft follows the newest version and changes           *)
(*                  something, the approval binds the newest version, is   *)
(*                  unspent, and its device is listed in the newest; then  *)
(*                  the draft is signed as it is, spent (`RunSpend`, in    *)
(*                  the `before_publish` of `amend_with_held`), and        *)
(*                  published                                              *)
(*   DraftsAsk      the root key asks for the owner's presence on the      *)
(*                  node's screen, so a draft is asked about first         *)
(*                  (`draft_presence`, agency#5954)                        *)
(*   AskDraft       one `draft_approvals::approve` for such a key: under   *)
(*                  the lock, the checks of ApproveDraft, the one place    *)
(*                  for a prompt, and the approval spent on disk; the lock *)
(*                  is given back before the prompt goes up                *)
(*   draft[d].prompt where the prompt for it stands: "up", "allowed" once  *)
(*                  the owner pressed, "over" once it was refused, ran out *)
(*                  of time, signed, or was lost with a node that stopped  *)
(*   draft[d].asked how many prompts it raised: a ghost variable           *)
(*   draft[d].pressed whether the owner allowed it: a ghost variable       *)
(*   SignDraft      `draft_approvals::sign_allowed`: under the lock again, *)
(*                  the checks again, then signed as it is and published   *)
(*                                                                         *)
(* What it leaves out: signatures and the prompt of root-sign (each version *)
(* is the root key's; what it checks is that a held change gets into one   *)
(* only through a run the owner listed it in), the outbox and the other    *)
(* nodes (they take versions as they are kept), the words of the prompt,   *)
(* the 5 held changes of an account (joins and devices: they take the same *)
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
    RootAsksPresence, \* the root key asks for presence: changes are held
    Approvals,        \* the approvals the owner's devices may sign, 1..N; {} leaves them out
    DraftApprovals,   \* the approvals of drafts they may sign, apart from Approvals; {} leaves them out
    DraftsAsk         \* the root key asks for the owner's presence before it signs a draft

(* No budget: a change to None takes the budget away. Budgets are whole dollars above 0. *)
None == 0
Changes == Budgets \cup {None}
(* `from` is the held change a version carries, or 0 for one made otherwise: the first version, a command, a request
   signed at once. *)
Version == [budget: Changes, unit: BOOLEAN, from: Handles \cup {0}, dev: BOOLEAN,
            via: Approvals \cup DraftApprovals \cup {0}]
First == [budget |-> None, unit |-> TRUE, from |-> 0, dev |-> TRUE, via |-> 0]
(* No mark: `at` 0 names no version. *)
NoMark == [at |-> 0, doc |-> First]

VARIABLES versions, held, req, run, lock, listed, approval, draft, spent

vars == <<versions, held, req, run, lock, listed, approval, draft, spent>>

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
RECURSIVE SignFrom(_, _, _)
SignFrom(doc, hs, via) ==
    IF hs = <<>> THEN [todo |-> <<>>, dropped |-> {}]
    ELSE LET h == Head(hs)
             c == held[h].change
         IN IF Applies(c, doc)
            THEN LET next == [budget |-> c, unit |-> doc.unit, from |-> h, dev |-> doc.dev, via |-> via]
                     rest == SignFrom(next, Tail(hs), via)
                 IN [todo |-> <<[h |-> h, doc |-> next, step |-> "mark"]>> \o rest.todo,
                     dropped |-> rest.dropped]
            ELSE LET rest == SignFrom(doc, Tail(hs), via)
                 IN [todo |-> rest.todo, dropped |-> rest.dropped \cup {h}]

IdleRun == [pc |-> "idle", todo |-> <<>>, dropped |-> {}, via |-> 0]
IdleReq == [pc |-> "idle", change |-> None, same |-> FALSE, count |-> 0]

Init ==
    /\ versions = <<First>>
    /\ held = [h \in Handles |-> [state |-> "unused", change |-> None, mark |-> NoMark, used |-> {}]]
    /\ req = [r \in Requesters |-> IdleReq]
    /\ run = IdleRun
    /\ lock = "free"
    /\ listed = {}
    /\ approval = [a \in Approvals |-> [h |-> 0, after |-> 0]]
    /\ draft = [d \in DraftApprovals |-> [made |-> FALSE, budget |-> None, after |-> 0,
                                       prompt |-> "none", asked |-> 0, pressed |-> FALSE]]
    /\ spent = {}

----------------------------------------------------------------------------
(* The owner's request. *)

(* With a root key that asks for nothing, the request signs at once, under the lock. *)
AtOnce(r, c) ==
    /\ ~RootAsksPresence
    /\ req[r].pc = "idle"
    /\ lock = "free"
    /\ Applies(c, Last)
    /\ versions' = Append(versions, [budget |-> c, unit |-> Last.unit, from |-> 0, dev |-> Last.dev, via |-> 0])
    /\ UNCHANGED <<held, req, run, lock, listed, approval, draft, spent>>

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
    /\ UNCHANGED <<versions, held, run, listed, approval, draft, spent>>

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
              /\ held' = [held EXCEPT ![h] = [state |-> "waiting", change |-> req[r].change, mark |-> NoMark,
                                                used |-> {}]]
    /\ UNCHANGED <<versions, run, listed, approval, draft, spent>>

----------------------------------------------------------------------------
(* agency root-sign. *)

(* The owner lists some waiting changes, at most MostPerPrompt, and the root key signs them in one run, under the lock. *)
RunSign(S) ==
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ S # {}
    /\ S \subseteq Waiting
    /\ Cardinality(S) <= MostPerPrompt
    /\ LET signed == SignFrom(Last, Ordered(S), 0)
       IN run' = [pc |-> "publishing", todo |-> signed.todo, dropped |-> signed.dropped, via |-> 0]
    /\ lock' = "run"
    /\ listed' = listed \cup S
    /\ UNCHANGED <<versions, held, req, approval, draft, spent>>

Next1 == Head(run.todo)

(* The held change is marked with the version it is about to be published in. *)
RunMark ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "mark"
    /\ held' = [held EXCEPT ![Next1.h].mark = [at |-> Len(versions) + 1, doc |-> Next1.doc],
                             ![Next1.h].used = IF run.via = 0 THEN @ ELSE @ \cup {run.via}]
    /\ run' = [run EXCEPT !.todo = <<[Next1 EXCEPT !.step = "publish"]>> \o Tail(run.todo)]
    /\ UNCHANGED <<versions, req, lock, listed, approval, draft, spent>>

(* orgs::publish of the signed version. *)
RunPublish ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "publish"
    /\ versions' = Append(versions, Next1.doc)
    /\ run' = [run EXCEPT !.todo = <<[Next1 EXCEPT !.step = "settle"]>> \o Tail(run.todo)]
    /\ UNCHANGED <<held, req, lock, listed, approval, draft, spent>>

(* settle(Some(version)): the held change is marked signed. *)
RunSettle ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "settle"
    /\ held' = IF Next1.h = 0 THEN held ELSE [held EXCEPT ![Next1.h].state = "signed"]
    /\ run' = [run EXCEPT !.todo = Tail(run.todo)]
    /\ UNCHANGED <<versions, req, lock, listed, approval, draft, spent>>

(* settle(None) for each dropped change, and the run ends. *)
RunEnd ==
    /\ run.pc = "publishing"
    /\ run.todo = <<>>
    /\ held' = [h \in Handles |-> IF h \in run.dropped THEN [held[h] EXCEPT !.state = "gone"] ELSE held[h]]
    /\ run' = IdleRun
    /\ lock' = "free"
    /\ UNCHANGED <<versions, req, listed, approval, draft, spent>>

----------------------------------------------------------------------------
(* An approval from one of the owner's devices (agency#2794). *)

(* A device signs an approval of the waiting change h, binding the newest version. It may sign it at any time, and a
   copy of it may be sent any number of times: only what the node checks stands between it and a version. *)
MakeApproval(a, h) ==
    /\ approval[a].h = 0
    /\ h \in Waiting
    /\ approval' = [approval EXCEPT ![a] = [h |-> h, after |-> Len(versions)]]
    /\ UNCHANGED <<versions, held, req, run, lock, listed, draft, spent>>

(* The model holds a change as a root key that asks for presence does. A key that asks for nothing, the only one an
   approval signs with, holds the changes that need the platform's presence the same way (`cannot_sign_here`), and those
   are the changes an approval is for. *)

(* held_approvals::approve: under the lock, the change waits, the approval binds the newest version and was not spent
   on it, and its device is listed in the newest version; then a run of that one change, on the approval. *)
Approve(a) ==
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ LET h == approval[a].h
       IN /\ h \in Waiting
          /\ approval[a].after = Len(versions)
          /\ a \notin held[h].used
          /\ Last.dev
          /\ LET signed == SignFrom(Last, <<h>>, a)
             IN run' = [pc |-> "publishing", todo |-> signed.todo, dropped |-> signed.dropped, via |-> a]
    /\ lock' = "run"
    /\ UNCHANGED <<versions, held, req, listed, approval, draft, spent>>

(* A version that takes the approving device out (a command, or a held change that removes it). *)
CliRevoke ==
    /\ Approvals \cup DraftApprovals # {}
    /\ lock = "free"
    /\ Last.dev
    /\ versions' = Append(versions, [Last EXCEPT !.dev = FALSE, !.from = 0, !.via = 0])
    /\ UNCHANGED <<held, req, run, lock, listed, approval, draft, spent>>

----------------------------------------------------------------------------
(* An approval of a draft from one of the owner's devices (agency#4220): the draft is a whole next version, here the
   budget it makes, and the approval binds it and the newest version. *)

(* A device signs an approval of a draft that follows the newest version and changes something. A copy may be sent any
   number of times. *)
MakeDraft(d, c) ==
    /\ ~draft[d].made
    /\ Applies(c, Last)
    /\ draft' = [draft EXCEPT ![d].made = TRUE, ![d].budget = c, ![d].after = Len(versions)]
    /\ UNCHANGED <<versions, held, req, run, lock, listed, approval, spent>>

(* draft_approvals::approve: under the lock, the draft still follows the newest version and changes something, the
   approval binds that version and is unspent, and its device is listed in the newest; then the draft is signed as it is. *)
ApproveDraft(d) ==
    /\ ~DraftsAsk
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ draft[d].made
    /\ draft[d].after = Len(versions)
    /\ d \notin spent
    /\ Last.dev
    /\ Applies(draft[d].budget, Last)
    /\ LET next == [budget |-> draft[d].budget, unit |-> Last.unit, from |-> 0, dev |-> Last.dev, via |-> d]
       IN run' = [pc |-> "publishing", todo |-> <<[h |-> 0, doc |-> next, step |-> "spend"]>>, dropped |-> {}, via |-> d]
    /\ lock' = "run"
    /\ UNCHANGED <<versions, held, req, listed, approval, draft, spent>>

(* The approval is spent once the version is signed and before it is published (`before_publish`). *)
RunSpend ==
    /\ run.pc = "publishing"
    /\ run.todo # <<>>
    /\ Next1.step = "spend"
    /\ spent' = spent \cup {run.via}
    /\ run' = [run EXCEPT !.todo = <<[Next1 EXCEPT !.step = "publish"]>> \o Tail(run.todo)]
    /\ UNCHANGED <<versions, held, req, lock, listed, approval, draft>>

(* With a root key that asks for presence (agency#5954): what `ApproveDraft` checks but the spending, against the newest
   version as it is when this is asked. *)
Fits(d) ==
    /\ Len(versions) = draft[d].after
    /\ Last.dev
    /\ Applies(draft[d].budget, Last)

(* The approval is taken and spent, and the prompt goes up. No lock is held from here to `SignDraft`. *)
AskDraft(d) ==
    /\ DraftsAsk
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ draft[d].made
    /\ d \notin spent \* one prompt for one approval
    /\ \A o \in DraftApprovals : draft[o].prompt \notin {"up", "allowed"}
    /\ Fits(d) \* before the prompt
    /\ spent' = spent \cup {d}
    /\ draft' = [draft EXCEPT ![d].prompt = "up", ![d].asked = @ + 1]
    /\ UNCHANGED <<versions, held, req, run, lock, listed, approval>>

(* The owner allows it, or refuses, or lets the time run out, at any moment. *)
AnswerDraft(d) ==
    /\ draft[d].prompt = "up"
    /\ \/ draft' = [draft EXCEPT ![d].prompt = "allowed", ![d].pressed = TRUE]
       \/ draft' = [draft EXCEPT ![d].prompt = "over"]
    /\ UNCHANGED <<versions, held, req, run, lock, listed, approval, spent>>

(* Everything is checked again under the lock; then the draft is signed, or nothing is. The prompt is over either way. *)
SignDraft(d) ==
    /\ run.pc = "idle"
    /\ lock = "free"
    /\ draft[d].prompt = "allowed"
    /\ draft' = [draft EXCEPT ![d].prompt = "over"]
    /\ IF Fits(d) \* after the press
       THEN LET next == [budget |-> draft[d].budget, unit |-> Last.unit, from |-> 0, dev |-> Last.dev, via |-> d]
            IN /\ run' = [pc |-> "publishing", todo |-> <<[h |-> 0, doc |-> next, step |-> "publish"]>>,
                          dropped |-> {}, via |-> d]
               /\ lock' = "run"
       ELSE UNCHANGED <<run, lock>>
    /\ UNCHANGED <<versions, held, req, listed, approval, spent>>

----------------------------------------------------------------------------
(* What else happens on the root's node. *)

CliBudget(c) ==
    /\ lock = "free"
    /\ Applies(c, Last)
    /\ versions' = Append(versions, [budget |-> c, unit |-> TRUE, from |-> 0, dev |-> Last.dev, via |-> 0])
    /\ UNCHANGED <<held, req, run, lock, listed, approval, draft, spent>>

CliUnit ==
    /\ lock = "free"
    /\ versions' = Append(versions, [budget |-> None, unit |-> ~Last.unit, from |-> 0, dev |-> Last.dev, via |-> 0])
    /\ UNCHANGED <<held, req, run, lock, listed, approval, draft, spent>>

Refuse(h) ==
    /\ h \in Waiting
    /\ held' = [held EXCEPT ![h].state = "gone"]
    /\ UNCHANGED <<versions, req, run, lock, listed, approval, draft, spent>>

Expire(h) ==
    /\ held[h].state \in {"waiting", "signed"}
    /\ held' = [held EXCEPT ![h].state = "gone"]
    /\ UNCHANGED <<versions, req, run, lock, listed, approval, draft, spent>>

(* The node stops: the requests, the run and the draft that waits in memory are lost, and so is the lock; the files stay. *)
Crash ==
    /\ \/ run.pc # "idle"
       \/ \E r \in Requesters : req[r].pc # "idle"
       \/ \E d \in DraftApprovals : draft[d].prompt \in {"up", "allowed"}
    /\ req' = [r \in Requesters |-> IdleReq]
    /\ run' = IdleRun
    /\ lock' = "free"
    /\ draft' = [d \in DraftApprovals |->
                  IF draft[d].prompt \in {"up", "allowed"} THEN [draft[d] EXCEPT !.prompt = "over"] ELSE draft[d]]
    /\ UNCHANGED <<versions, held, listed, approval, spent>>

Next ==
    \/ \E r \in Requesters, c \in Changes : AtOnce(r, c) \/ RequestCheck(r, c)
    \/ \E r \in Requesters : RequestHold(r)
    \/ \E S \in SUBSET Handles : RunSign(S)
    \/ RunMark \/ RunPublish \/ RunSettle \/ RunEnd
    \/ \E c \in Changes : CliBudget(c)
    \/ CliUnit
    \/ \E a \in Approvals, h \in Handles : MakeApproval(a, h)
    \/ \E a \in Approvals : Approve(a)
    \/ \E d \in DraftApprovals, c \in Changes : MakeDraft(d, c)
    \/ \E d \in DraftApprovals : ApproveDraft(d) \/ AskDraft(d) \/ AnswerDraft(d) \/ SignDraft(d)
    \/ RunSpend
    \/ CliRevoke
    \/ \E h \in Handles : Refuse(h) \/ Expire(h)
    \/ Crash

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
         /\ held[h].used \subseteq Approvals
    /\ spent \subseteq DraftApprovals
    /\ lock \in {"free", "run"} \cup Requesters

(* Nothing is applied without the root's signature: a held change is in a version only after the owner listed it in
   a run of `agency root-sign`, whose prompt names it, or on an approval a device made of that very change. *)
OnlyTheRootApplies ==
    \A i \in 1..Len(versions) :
        versions[i].from \in Handles =>
            \/ versions[i].from \in listed
            \/ versions[i].via \in Approvals /\ approval[versions[i].via].h = versions[i].from

(* An approval signs one version at most, a node that stopped between its mark and its version included. *)
ApprovalOnce ==
    \A a \in Approvals : Cardinality({i \in 1..Len(versions) : versions[i].via = a}) <= 1

(* Every version signed on an approval has that approval spent on its change, in the write that marked it. *)
ApprovalSpent ==
    \A i \in 1..Len(versions) :
        versions[i].via \in Approvals => versions[i].via \in held[versions[i].from].used

(* An approval signs only the change it names, onto the version it binds, by a device that version lists: a device an
   earlier version took out approves nothing after it. *)
ApprovalBound ==
    \A i \in 2..Len(versions) :
        versions[i].via \in Approvals =>
            /\ approval[versions[i].via].h = versions[i].from
            /\ approval[versions[i].via].after = i - 1
            /\ versions[i - 1].dev

(* An approval of a draft signs one version at most, a node that stopped between spending it and publishing included. *)
DraftOnce ==
    \A d \in DraftApprovals : Cardinality({i \in 1..Len(versions) : versions[i].via = d}) <= 1

(* Every version signed on an approval of a draft has it spent. *)
DraftSpent ==
    \A i \in 1..Len(versions) : versions[i].via \in DraftApprovals => versions[i].via \in spent

(* An approval of a draft signs exactly that draft, onto the version it binds, by a device that version lists, and carries
   no held change in. *)
DraftBound ==
    \A i \in 2..Len(versions) :
        versions[i].via \in DraftApprovals =>
            /\ draft[versions[i].via].after = i - 1
            /\ versions[i - 1].dev
            /\ versions[i].budget = draft[versions[i].via].budget
            /\ versions[i].unit = versions[i - 1].unit
            /\ versions[i].from = 0

(* With a root key that asks for presence, an approval alone signs nothing: every version signed on an approval of a draft
   is one the owner allowed at the prompt that named it. *)
DraftAllowed ==
    DraftsAsk => \A i \in 1..Len(versions) :
        versions[i].via \in DraftApprovals => draft[versions[i].via].pressed

(* An approval raises one prompt at most, whatever the owner answered and wherever the node stopped. *)
DraftAskedOnce == \A d \in DraftApprovals : draft[d].asked <= 1

(* One prompt is on the screen at a time. *)
OnePrompt == Cardinality({d \in DraftApprovals : draft[d].prompt = "up"}) <= 1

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
