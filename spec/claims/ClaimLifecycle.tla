---------------------------- MODULE ClaimLifecycle ----------------------------
(***************************************************************************)
(* The claim of a seat (docs/protocol.md, "Claim link"): the owner makes a *)
(* link for a seat, the person redeems it with a device key, and the owner *)
(* confirms the claim, from the terminal or from a client: signed at once, *)
(* or, when the root key asks for the owner's presence or the org takes    *)
(* approvals from the owner's devices, held for `agency root-sign`, for    *)
(* the node's own presence prompt, or for a device. A redeemed claim       *)
(* that is not confirmed ends after seven days; a rejected one is gone.    *)
(*                                                                         *)
(* Two seats: a key and a claim of one are seen by the other, and a new   *)
(* link takes the place of the older one of its own seat only. Time is     *)
(* whole days, kept as the days left (see "Time" below).                   *)
(*                                                                         *)
(* Names in this model, and what they are in the code (`claims.rs` of      *)
(* agency-core, and `pending_root.rs` for the held confirmation):          *)
(*   st[l]        the `ClaimState` of the record of link l: "open"         *)
(*                (`Open`), "redeemed" (`Redeemed`), "confirmed"           *)
(*                (`Confirmed`), or "none" (no record: `remove_claim`)     *)
(*   mLeft[l]     the days left of the link's life: `expires_at` is        *)
(*                `CLAIM_DAYS` after it was made, and the link is expired  *)
(*                when none is left                                        *)
(*   eLeft[l], key[l]   the `Redemption`: the days left of the owner's     *)
(*                time to confirm (`redeemed_at` and `CLAIM_DAYS`), and    *)
(*                `public_key`                                             *)
(*   Days         `CLAIM_DAYS` (7 in the code)                             *)
(*   Ended(l)     `Redemption::has_ended`: the time the owner has to       *)
(*                confirm is `CLAIM_DAYS` after the redeem, the end itself *)
(*                included (no day left)                                   *)
(*   IsWaiting    `is_waiting`: redeemed, and not ended                    *)
(*   CanHost      `waiting_with`, which `can_host` and `keep_sign_in`      *)
(*                read: the claim waits, redeemed with that key            *)
(*   MarkFinds    `redeemed_with`, which `mark_confirmed` reads: redeemed  *)
(*                with that key, whether or not its time has run out       *)
(*   Pending      `claims::pending`, the owner's list                      *)
(*   Told         `claims::state`, what `GET /api/claim` tells the person  *)
(*   HeldBy       `is_held_by_a_claim`: a key a waiting or a confirmed     *)
(*                claim holds                                              *)
(*   SeatInvite   `seat_invite`: one link for the seat, and the record of   *)
(*                the earlier one is removed                               *)
(*   Redeem       `redeem` with `open_claim`: the code is spent, once, by *)
(*                a browser that signs it with the key it sends            *)
(*                (`claim::proves_key`), so a key is redeemed for one      *)
(*                address only                                             *)
(*   otherAddress whether each link of a seat was made for an address of   *)
(*                its own (TRUE) or all for one (FALSE): all the model     *)
(*                keeps of an address                                      *)
(*   Waiting      the claim of a seat that `waiting_with` finds by the     *)
(*                seat and the key, not by the link: what a held           *)
(*                confirmation is checked against when it is signed, and   *)
(*                what `keep_sign_in` reads                                *)
(*   ConfirmNow   `confirm`, at the terminal: the seat becomes a member    *)
(*                and the claim is marked, as one step under the write     *)
(*                lock                                                     *)
(*   holds        why `confirm_from_client` holds: the root key asks for   *)
(*                presence (`must_hold`), the org takes approvals from the *)
(*                owner's devices (`held_approvals::is_on`; only where the *)
(*                key asks for none), or nothing                           *)
(*   ConfirmFromClient   `confirm_from_client` where nothing holds: signed *)
(*                at once; `alone` of a member says that this made it      *)
(*   Hold         `hold_confirmation`: the confirmation is held (`held`)   *)
(*   held         the confirmations held for the owner, one                *)
(*                for a seat at most (`pending_root::held_claim`); `seen`  *)
(*                is the pairing code the owner compared; `signed` is the  *)
(*                `SigningMark` of the held change once its version is     *)
(*                kept, which reads it as no longer waiting                *)
(*   RunCheck, RunKeep, RunPublish, RunMark   `pending_root::sign_held`:   *)
(*                `can_host` when the root signs, `keep_sign_in` before    *)
(*                the version is published, `orgs::publish`, then          *)
(*                `mark_confirmed`; `run` is the run, `members` the        *)
(*                versions that made the seat a member                     *)
(*   asked        the held confirmation the node's presence prompt names    *)
(*                (`claim_presence::Prompt`), or `NotAsked` with no prompt  *)
(*   Ask, AnswerNo, AnswerYes   `claim_presence::raise`, `answer` refused,  *)
(*                and `sign`: what the owner allows signs the confirmation  *)
(*                the prompt named if it is still held, and no other        *)
(*   Stop         the node stops: the run in memory is lost, the files    *)
(*                stay; a member whose run stopped is `cut`                *)
(*   ConfirmAgain `confirm` for a seat that is a member already with the   *)
(*                claim's key (`is_hosted_with`): it finds the claim, the  *)
(*                end ignored, and marks it                                *)
(*   NodeMarks    `claims::mark_hosted_claims`, the node's own pass (at    *)
(*                start and every 30 seconds): a redeemed claim whose seat *)
(*                is a member with the claim's key is marked, the end      *)
(*                ignored, with nobody to ask; it takes the write lock a   *)
(*                run holds, so it runs between runs                       *)
(*   seen, pairing  the owner's pairing code, compared with the key's in   *)
(*                `confirm` and `hold_confirmation` (`redeemed_with_       *)
(*                pairing`); a member is the one whose key the owner saw   *)
(*   Reject       `claims::reject`: the record is removed, and the link    *)
(*                stays spent (a new link is needed)                       *)
(*   Tick         time passing, at any moment                              *)
(*                                                                         *)
(* What a claim that ended may do: a confirmation is checked at the        *)
(* request, when the root signs (RunCheck) and again before the version is *)
(* published (RunKeep, the check that decides: with it taken out RunCheck  *)
(* alone does not stop a claim that ended in between). After the publish   *)
(* the end is no longer looked at: the root has signed and the version is  *)
(* out, so the claim is marked, and a stop between the publish and the     *)
(* mark is mended by the node's own pass (NodeMarks), and by `confirm`     *)
(* again for the owner who asks first, with no end to look at.             *)
(*                                                                         *)
(* Time. A time is read in one way only: a link is expired, and a claim   *)
(* has ended, when `Days` days have passed since it was made, or since it  *)
(* was redeemed, the day itself included. So the model keeps the days that *)
(* are left of each (`mLeft`, `eLeft`, from `Days` down to 0), and a day   *)
(* (`Tick`) takes one off each, none going below 0; it keeps no clock and  *)
(* no time of its own, so time has no end and two states that differ only  *)
(* in how long ago the same days began are one. What else a time says is   *)
(* a yes or no that is settled when the second time is known, and kept as  *)
(* it is: `inTime[l]` (the redeem found a day left of the link: the link   *)
(* was not expired), and `inTime` of a member and of a run (the claim      *)
(* still waited when it was last looked at: not ended). The days left of a *)
(* link that was never made, and of a claim that was never redeemed, are   *)
(* not counted down: they are given when the link is made and when the     *)
(* claim is redeemed. A model that keeps the times themselves, with `now`  *)
(* bounded for TLC, maps to this one by those days left, and every step of *)
(* it is a step of this one (a day that changes nothing is no step), so    *)
(* nothing that model can reach is left out here.                          *)
(*                                                                         *)
(* What it leaves out: the address itself and the sign-in (an address the  *)
(* claim is not for is refused without spending the link), a person who    *)
(* signs in with two addresses in one browser, the key's checks            *)
(* (device key, label), the pairing code's text (a key stands for its      *)
(* code), the other nodes, a stop at any step but the run's, and the       *)
(* client.                                                                 *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    SeatA,    \* the links the owner may make for one seat, each one new
    SeatB,    \* and for the other
    Keys,     \* the device keys a browser may make
    Days      \* CLAIM_DAYS, scaled down

Links == SeatA \cup SeatB

(* Two links are for the same seat. *)
SameSeat(l, o) == (l \in SeatA /\ o \in SeatA) \/ (l \in SeatB /\ o \in SeatB)

VARIABLES mLeft, st, eLeft, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds

vars == <<mLeft, st, eLeft, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds>>

NoKey == "none"

(* Two links of one seat were made for one address. *)
SameAddress(l, o) == l = o \/ ~otherAddress

(* The keys a browser may make are alike: no rule reads one apart from another, only whether two are the same. TLC checks one
   order of them. The liveness configuration does not use this: TLC's check of a property is not sound with symmetry. *)
KeySymmetry == Permutations(Keys)

(* One day less, and none when none is left. *)
Dec(n) == IF n = 0 THEN 0 ELSE n - 1

(* A link made `Days` ago is expired, the end itself included. *)
Expired(l) == mLeft[l] = 0

(* The time the owner has to confirm a redeemed claim has run out, the end itself included. *)
Ended(l) == eLeft[l] = 0

IsWaiting(l) == st[l] = "redeemed" /\ ~Ended(l)

(* The claim waits, redeemed with that key. *)
CanHost(l, k) == IsWaiting(l) /\ key[l] = k

(* The claims of the seat of link l that wait, redeemed with that key: one at most. *)
Waiting(l, k) == {o \in Links : SameSeat(o, l) /\ CanHost(o, k)}

(* The claim is redeemed with that key, whether or not its time has run out. *)
MarkFinds(l, k) == st[l] = "redeemed" /\ key[l] = k

(* A key that a waiting or a confirmed claim holds. *)
HeldBy(k) == \E o \in Links : key[o] = k /\ (st[o] = "confirmed" \/ IsWaiting(o))

(* A key that is already the device of a member the claims made: the definition refuses a key it has (`OrgDefinition`'s
   own checks, which `host_in`'s version goes through). *)
KeyIsMember(k) == \E m \in members : m.k = k

Pending == {l \in Links : st[l] = "redeemed" /\ ~Ended(l)}

(* What `GET /api/claim` tells of the claim of link l: waiting while the owner can still confirm it. *)
Told(l) ==
    IF st[l] = "redeemed" /\ ~Ended(l) THEN "waiting"
    ELSE IF st[l] = "confirmed" THEN "in"
    ELSE "nothing"

IdleRun == [pc |-> "idle", l |-> 0, conf |-> 0, k |-> NoKey, seen |-> NoKey, inTime |-> TRUE, named |-> NoKey]

(* No prompt is on the node's screen. *)
NotAsked == [l |-> 0, k |-> NoKey, seen |-> NoKey, signed |-> FALSE]

Init ==
    /\ mLeft = [l \in Links |-> Days]
    /\ st = [l \in Links |-> "none"]
    /\ eLeft = [l \in Links |-> 0]
    /\ inTime = [l \in Links |-> TRUE]
    /\ key = [l \in Links |-> NoKey]
    /\ redeems = [l \in Links |-> 0]
    /\ made = {}
    /\ held = {}
    /\ run = IdleRun
    /\ members = {}
    /\ asked = NotAsked
    /\ otherAddress \in BOOLEAN
    /\ holds \in {"nothing", "presence", "approvals"}

----------------------------------------------------------------------------
(* The owner makes a link; the person redeems it. *)

(* One link for a seat: the record of the earlier one of that seat is removed. *)
SeatInvite(l) ==
    /\ l \notin made
    /\ made' = made \cup {l}
    /\ st' = [o \in Links |-> IF o = l THEN "open" ELSE IF SameSeat(o, l) THEN "none" ELSE st[o]]
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, held, run, members, asked, otherAddress, holds>>

(* The code is spent once: a link that is not open is unknown. Nothing is kept for an expired link, nor for a key
   another claim holds. *)
Redeem(l, k) ==
    /\ st[l] = "open"
    /\ ~Expired(l)
    /\ ~HeldBy(k)
    /\ \A o \in Links : (SameSeat(o, l) /\ key[o] = k) => SameAddress(o, l)
    /\ st' = [st EXCEPT ![l] = "redeemed"]
    /\ key' = [key EXCEPT ![l] = k]
    /\ eLeft' = [eLeft EXCEPT ![l] = Days]
    /\ inTime' = [inTime EXCEPT ![l] = ~Expired(l)]
    /\ redeems' = [redeems EXCEPT ![l] = @ + 1]
    /\ UNCHANGED <<mLeft, made, held, run, members, asked, otherAddress, holds>>

----------------------------------------------------------------------------
(* The owner confirms with the pairing code of the key it saw on the person's screen: the claim that waits for the seat
   must hold that key (a stale list, or a claim that was replaced, is not confirmed). The version is signed at once. *)

Confirm(l, s, alone) ==
    /\ run.pc = "idle"
    /\ IsWaiting(l)
    /\ s = key[l]
    /\ ~KeyIsMember(key[l])
    /\ members' = members \cup {[l |-> l, k |-> key[l], seen |-> s, inTime |-> ~Ended(l), cut |-> FALSE,
                              alone |-> alone]}
    /\ st' = [st EXCEPT ![l] = "confirmed"]
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, made, held, run, asked, otherAddress, holds>>

(* At the terminal, whatever holds a client's confirmation. *)
ConfirmNow(l, s) == Confirm(l, s, FALSE)

(* A confirmation from a client waits for the owner: at the terminal, at the prompt, or on a device whose key the hardware
   keeps. *)
MustHold == holds \in {"presence", "approvals"}

ConfirmFromClient(l, s) == ~MustHold /\ Confirm(l, s, TRUE)

(* The claim `confirm` finds when the seat is a member with its key already: redeemed, the end ignored, as
   `mark_confirmed` finds it. *)
ConfirmFinds(l) == st[l] = "redeemed"

(* confirm again, for a seat that a run made a member and stopped before the mark: the claim is marked. *)
ConfirmAgain(l, s) ==
    /\ run.pc = "idle"
    /\ ConfirmFinds(l)
    /\ s = key[l]
    /\ \E m \in members : m.l = l /\ m.k = key[l]
    /\ st' = [st EXCEPT ![l] = "confirmed"]
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds>>

(* The node marks, by itself, the claim of a seat that is a member with its key: a run that stopped before the mark,
   whichever way the owner confirmed. A run that has marked it first finds it marked (`mark_confirmed`). *)
NodeMarks(l) ==
    /\ run.pc = "idle"
    /\ st[l] = "redeemed"
    /\ \E m \in members : m.l = l /\ m.k = key[l]
    /\ st' = [st EXCEPT ![l] = "confirmed"]
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds>>

(* The owner refuses it: the record is removed, and the link stays spent. *)
Reject(l) ==
    /\ IsWaiting(l)
    /\ st' = [st EXCEPT ![l] = "none"]
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds>>

----------------------------------------------------------------------------
(* The owner confirms from the client where it must be held: the confirmation waits, and is signed in a run of `agency
   root-sign`, or of an approval from the owner's device, which signs in the same steps. *)

(* A seat has one held confirmation: the same one again is the same, another replaces it. *)
Hold(l, s) ==
    /\ MustHold
    /\ IsWaiting(l)
    /\ s = key[l]
    /\ held' = {h \in held : ~SameSeat(h.l, l)} \cup {[l |-> l, k |-> key[l], seen |-> s, signed |-> FALSE]}
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, run, members, asked, otherAddress, holds>>

(* The held change the run has. *)
RunsHeld == [l |-> run.conf, k |-> run.k, seen |-> run.seen, signed |-> FALSE]

(* When the root signs a held confirmation, it is checked again: a claim that no longer waits with that key, or whose
   key is a member's, is dropped. The end is looked at once more in RunKeep, which is the check that decides. *)
Check(h, named) ==
    /\ run.pc = "idle"
    /\ h \in held
    /\ ~h.signed
    /\ IF Waiting(h.l, h.k) # {} /\ ~KeyIsMember(h.k)
       THEN /\ \E o \in Waiting(h.l, h.k) :
                 run' = [pc |-> "checked", l |-> o, conf |-> h.l, k |-> h.k, seen |-> h.seen, inTime |-> TRUE,
                         named |-> named]
            /\ UNCHANGED held
       ELSE held' = held \ {h} /\ UNCHANGED run
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, members, otherAddress, holds>>

(* A run of `agency root-sign`: no prompt of the node's names what it signs. *)
RunCheck(h) == Check(h, NoKey) /\ UNCHANGED asked

----------------------------------------------------------------------------
(* The node's own presence prompt, for one held confirmation at a time. *)

Ask(h) ==
    /\ holds = "presence"
    /\ asked = NotAsked
    /\ h \in held
    /\ ~h.signed
    /\ asked' = h
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, held, run, members, otherAddress, holds>>

(* The owner refuses at the prompt, or its time runs out. *)
AnswerNo ==
    /\ asked # NotAsked
    /\ asked' = NotAsked
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, held, run, members, otherAddress, holds>>

(* The owner allows it: the confirmation the prompt named is signed if it is still held, and no other. *)
AnswerYes ==
    /\ asked # NotAsked
    /\ run.pc = "idle"
    /\ IF asked \in held THEN Check(asked, asked.k)
       ELSE UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, held, run, members, otherAddress, holds>>
    /\ asked' = NotAsked

(* Once more before the version is published: the person's address becomes the member's sign-in. The run keeps
   whether the claim still waited at this moment. *)
RunKeep ==
    /\ run.pc = "checked"
    /\ IF Waiting(run.l, run.k) # {}
       THEN \E o \in Waiting(run.l, run.k) : run' = [run EXCEPT !.pc = "kept", !.l = o, !.inTime = ~Ended(o)]
       ELSE run' = IdleRun
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, held, members, asked, otherAddress, holds>>

(* orgs::publish: the seat is a member, and the held change reads as signed (its `SigningMark`). *)
RunPublish ==
    /\ run.pc = "kept"
    /\ members' = members \cup {[l |-> run.l, k |-> run.k, seen |-> run.seen, inTime |-> run.inTime, cut |-> FALSE,
                              alone |-> FALSE]}
    /\ run' = [run EXCEPT !.pc = "published"]
    /\ held' = IF RunsHeld \in held THEN (held \ {RunsHeld}) \cup {[RunsHeld EXCEPT !.signed = TRUE]} ELSE held
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, asked, otherAddress, holds>>

(* The claim is marked confirmed: the one the run kept. In the code no link of the org is made while a run signs
   (`seat_invite` and the run hold the org's versions), so by the seat and the key `mark_confirmed` finds that one;
   the model lets a link be made during a run, for the checks before the publish. It has no end to look at: the root has signed and the version is out. A claim that
   is no longer there to mark ends the run with an error. *)
RunMark ==
    /\ run.pc = "published"
    /\ IF MarkFinds(run.l, run.k)
       THEN st' = [st EXCEPT ![run.l] = "confirmed"] /\ held' = held \ {[RunsHeld EXCEPT !.signed = TRUE]}
       ELSE UNCHANGED <<st, held>>
    /\ run' = IdleRun
    /\ UNCHANGED <<mLeft, eLeft, inTime, key, redeems, made, members, asked, otherAddress, holds>>

(* The node stops: the run in memory is lost, the files stay. A member the run had made is not marked. *)
Stop ==
    /\ run.pc # "idle"
    /\ run' = IdleRun
    /\ members' = {IF run.pc = "published" /\ m.l = run.l /\ m.k = run.k THEN [m EXCEPT !.cut = TRUE] ELSE m :
                    m \in members}
    /\ UNCHANGED <<mLeft, st, eLeft, inTime, key, redeems, made, held, asked, otherAddress, holds>>

----------------------------------------------------------------------------
(* A day passes, at any moment: a made link and a redeemed claim have one day less. A day that finds none left changes
   nothing, so the time has no end and the days that are left are all there is of it. *)
Tick ==
    /\ mLeft' = [l \in Links |-> IF l \in made THEN Dec(mLeft[l]) ELSE mLeft[l]]
    /\ eLeft' = [l \in Links |-> Dec(eLeft[l])]
    /\ UNCHANGED <<st, inTime, key, redeems, made, held, run, members, asked, otherAddress, holds>>

Next ==
    \/ \E l \in Links : SeatInvite(l) \/ Reject(l) \/ NodeMarks(l)
    \/ \E l \in Links, s \in Keys : ConfirmNow(l, s) \/ ConfirmFromClient(l, s) \/ ConfirmAgain(l, s) \/ Hold(l, s)
    \/ \E l \in Links, k \in Keys : Redeem(l, k)
    \/ \E h \in held : RunCheck(h) \/ Ask(h)
    \/ AnswerNo \/ AnswerYes
    \/ RunKeep \/ RunPublish \/ RunMark \/ Stop
    \/ Tick

(* What is fair: a run that has begun goes on, and the node's pass marks a claim it can: the pass finds the write lock
   free between two runs, and the node does not stop for ever each time between them (strong fairness, as it is enabled
   between runs only). The owner is not assumed to confirm again. *)
Fairness ==
    /\ WF_vars(RunKeep \/ RunPublish \/ RunMark)
    /\ SF_vars(\E l \in Links : NodeMarks(l))

Spec == Init /\ [][Next]_vars /\ Fairness

(* What the refinement check of the module's comment follows: the steps without the fairness. *)
Machine == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ \A l \in Links :
         /\ mLeft[l] \in 0..Days
         /\ eLeft[l] \in 0..Days
         /\ inTime[l] \in BOOLEAN
         /\ st[l] \in {"none", "open", "redeemed", "confirmed"}
         /\ key[l] \in Keys \cup {NoKey}
         /\ redeems[l] \in 0..1
    /\ run.pc \in {"idle", "checked", "kept", "published"}
    /\ run.inTime \in BOOLEAN
    /\ run.conf \in Links \cup {0}
    /\ otherAddress \in BOOLEAN
    /\ holds \in {"nothing", "presence", "approvals"}
    /\ asked.l \in Links \cup {0}
    /\ \A h \in held : h.l \in Links /\ h.k \in Keys /\ h.seen \in Keys /\ h.signed \in BOOLEAN
    /\ \A m \in members : m.l \in Links /\ m.k \in Keys /\ m.seen \in Keys /\ m.inTime \in BOOLEAN /\ m.cut \in BOOLEAN
                           /\ m.alone \in BOOLEAN

(* One waiting claim for a seat: a new link takes the place of the older record. *)
OneWaitingClaimPerSeat ==
    \A l, o \in Links : (l # o /\ SameSeat(l, o)) => ~(IsWaiting(l) /\ IsWaiting(o))

(* A link is redeemed once: its code is spent, and a rejected claim does not open it again. *)
LinkRedeemedOnce == \A l \in Links : redeems[l] <= 1

(* A link that was not redeemed within its seven days is never redeemed: a claim, waiting or not, was redeemed
   before its link expired. `inTime` is kept by `Redeem`: the link had a day left. *)
RedeemedWithinLinkLife ==
    \A l \in Links : st[l] \in {"redeemed", "confirmed"} => inTime[l]

(* A seat has one held confirmation at most: `held_claim` finds the one for a seat, and a new one replaces it. *)
OneHeldPerSeat == \A h, o \in held : h # o => ~SameSeat(h.l, o.l)

(* A key is redeemed by one waiting claim at a time: a claim that ended holds none, so another may take the key. *)
NoTwoWaitingClaimsHoldOneKey ==
    \A l, o \in Links : (l # o /\ IsWaiting(l) /\ IsWaiting(o)) => key[l] # key[o]

(* A key is the device of one member the claims made: a claim that took a key the confirmed one of an ended claim
   still holds is not confirmed. *)
NoTwoMembersHoldOneKey == \A m, n \in members : m # n => m.k # n.k

(* The owner confirms the key it compared: the member's device is the key whose pairing code the owner read off the
   person's screen, not another that the claim came to hold. *)
ConfirmedWhatTheOwnerSaw == \A m \in members : m.seen = m.k

(* A confirmation from a client alone makes no member where the root key asks for the owner's presence, or where a browser's
   key may add a seat (the org takes approvals): there the owner signs, or a key the hardware keeps approves. *)
NoClientAloneWhereItIsHeld == \A m \in members : m.alone => holds = "nothing"

(* The claim a run signs is the one the owner confirmed, or one for the same address that took its place. *)
SignsTheClaimTheOwnerConfirmed == run.pc # "idle" => SameAddress(run.l, run.conf)

(* A run that began at the node's prompt signs the key of the confirmation the prompt named. *)
SignedWhatThePromptNamed == run.pc # "idle" /\ run.named # NoKey => run.k = run.named

(* A claim makes the seat a member only if it still waited when it was last looked at, before the version was
   published: one that had ended signs nothing. The version may be published after the end. `inTime` of a member is
   kept by `Confirm` and `RunKeep`: the claim had a day left when it was looked at. *)
NothingSignedAfterTheEnd == \A m \in members : m.inTime

(* A claim is marked confirmed only for a seat that is a member with its key: the node's pass does not mark a claim
   that nothing made a member. *)
ConfirmedHasItsMember ==
    \A l \in Links : st[l] = "confirmed" => \E m \in members : m.l = l /\ m.k = key[l]

(* A member that a run made is marked confirmed when the run is over, also when the end fell between the publish
   and the mark (the claim is gone only when a new link took its place). A run that stopped is mended below. *)
MemberIsMarked ==
    run.pc = "idle" => \A m \in members : ~m.cut => st[m.l] \in {"confirmed", "none"}

(* A member whose claim is not marked, with no run going, can be marked now: `confirm` again, with the pairing code of
   the claim's key, finds the claim, ended or not, and marks it. *)
Recoverable ==
    run.pc = "idle" =>
        \A m \in members :
            st[m.l] = "redeemed" => ENABLED (\E s \in Keys : ConfirmAgain(m.l, s))

(* A member whose run stopped is marked in the end, by the node's own pass and with nobody to ask: the claim is marked,
   or it is gone for a new link or a rejection. *)
CutMemberIsMarkedInTheEnd ==
    \A l \in Links :
        (\E m \in members : m.l = l /\ m.cut /\ st[l] = "redeemed") ~> st[l] # "redeemed"

(* What the owner's list and the person's `GET /api/claim` show of a claim is a claim that still lasts. *)
OnlyAClaimThatLastsIsShown ==
    /\ \A l \in Pending : st[l] = "redeemed" /\ ~Ended(l)
    /\ \A l \in Links : Told(l) = "waiting" => st[l] = "redeemed" /\ ~Ended(l)

=============================================================================
