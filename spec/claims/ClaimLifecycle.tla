---------------------------- MODULE ClaimLifecycle ----------------------------
(***************************************************************************)
(* The claim of a seat (docs/protocol.md, "Claim link"): the owner makes a *)
(* link for a seat, the person redeems it with a device key, and the owner *)
(* confirms the claim, from the terminal or, when the root key asks for    *)
(* the owner's presence, held for `agency root-sign`. A redeemed claim     *)
(* that is not confirmed ends after seven days; a rejected one is gone.    *)
(*                                                                         *)
(* Two seats: a key and a claim of one are seen by the other, and a new   *)
(* link takes the place of the older one of its own seat only. Time is     *)
(* whole days.                                                             *)
(*                                                                         *)
(* Names in this model, and what they are in the code (`claims.rs` of      *)
(* agency-core, and `pending_root.rs` for the held confirmation):          *)
(*   st[l]        the `ClaimState` of the record of link l: "open"         *)
(*                (`Open`), "redeemed" (`Redeemed`), "confirmed"           *)
(*                (`Confirmed`), or "none" (no record: `remove_claim`)     *)
(*   madeAt[l]    when the link was made: `expires_at` is `CLAIM_DAYS`     *)
(*                after it                                                 *)
(*   redeemedAt[l], key[l]   the `Redemption`: `redeemed_at`, `public_key` *)
(*   Days         `CLAIM_DAYS` (7 in the code)                             *)
(*   Ended(l)     `Redemption::has_ended`: the time the owner has to       *)
(*                confirm is `CLAIM_DAYS` after the redeem, the end itself *)
(*                included                                                 *)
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
(*   Redeem       `redeem` with `open_claim`: the code is spent, once      *)
(*   ConfirmNow   `confirm`: the seat becomes a member and the claim is    *)
(*                marked, as one step under the write lock                 *)
(*   Hold         `hold_confirmation`: the confirmation is held for the    *)
(*                root key's presence (`held`)                             *)
(*   RunCheck, RunKeep, RunPublish, RunMark   `pending_root::sign_held`:   *)
(*                `can_host` when the root signs, `keep_sign_in` before    *)
(*                the version is published, `orgs::publish`, then          *)
(*                `mark_confirmed`; `run` is the run, `members` the        *)
(*                versions that made the seat a member                     *)
(*   Reject       `claims::reject`: the record is removed, and the link    *)
(*                stays spent (a new link is needed)                       *)
(*   Tick         time passing, at any moment                              *)
(*                                                                         *)
(* What it leaves out: the address and the sign-in (an address the claim   *)
(* is not for is refused without spending the link), the key's checks      *)
(* (device key, label), the pairing code (a claim that was replaced is not *)
(* confirmed), the other nodes, a stop of the node between the publish and *)
(* the mark (`confirm` recognises the member and marks), and the client.   *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    SeatA,    \* the links the owner may make for one seat, each one new
    SeatB,    \* and for the other
    Keys,     \* the device keys a browser may make
    Days,     \* CLAIM_DAYS, scaled down
    MaxNow    \* bound on the time, for TLC

Links == SeatA \cup SeatB

(* Two links are for the same seat. *)
SameSeat(l, o) == (l \in SeatA /\ o \in SeatA) \/ (l \in SeatB /\ o \in SeatB)

VARIABLES now, st, madeAt, redeemedAt, key, redeems, made, held, run, members

vars == <<now, st, madeAt, redeemedAt, key, redeems, made, held, run, members>>

NoKey == "none"

(* The time the owner has to confirm a redeemed claim has run out, the end itself included. *)
Ended(l) == redeemedAt[l] + Days <= now

(* A link made `Days` ago is expired, the end itself included. *)
Expired(l) == madeAt[l] + Days <= now

IsWaiting(l) == st[l] = "redeemed" /\ ~Ended(l)

(* The claim waits, redeemed with that key. *)
CanHost(l, k) == IsWaiting(l) /\ key[l] = k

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

IdleRun == [pc |-> "idle", l |-> 0, k |-> NoKey, keptAt |-> 0]

Init ==
    /\ now = 0
    /\ st = [l \in Links |-> "none"]
    /\ madeAt = [l \in Links |-> 0]
    /\ redeemedAt = [l \in Links |-> 0]
    /\ key = [l \in Links |-> NoKey]
    /\ redeems = [l \in Links |-> 0]
    /\ made = {}
    /\ held = [l |-> 0, k |-> NoKey]
    /\ run = IdleRun
    /\ members = {}

----------------------------------------------------------------------------
(* The owner makes a link; the person redeems it. *)

(* One link for a seat: the record of the earlier one of that seat is removed. *)
SeatInvite(l) ==
    /\ l \notin made
    /\ made' = made \cup {l}
    /\ st' = [o \in Links |-> IF o = l THEN "open" ELSE IF SameSeat(o, l) THEN "none" ELSE st[o]]
    /\ madeAt' = [madeAt EXCEPT ![l] = now]
    /\ UNCHANGED <<now, redeemedAt, key, redeems, held, run, members>>

(* The code is spent once: a link that is not open is unknown. Nothing is kept for an expired link, nor for a key
   another claim holds. *)
Redeem(l, k) ==
    /\ st[l] = "open"
    /\ ~Expired(l)
    /\ ~HeldBy(k)
    /\ st' = [st EXCEPT ![l] = "redeemed"]
    /\ key' = [key EXCEPT ![l] = k]
    /\ redeemedAt' = [redeemedAt EXCEPT ![l] = now]
    /\ redeems' = [redeems EXCEPT ![l] = @ + 1]
    /\ UNCHANGED <<now, madeAt, made, held, run, members>>

----------------------------------------------------------------------------
(* The owner confirms, from the terminal. *)

ConfirmNow(l) ==
    /\ run.pc = "idle"
    /\ IsWaiting(l)
    /\ ~KeyIsMember(key[l])
    /\ members' = members \cup {[l |-> l, k |-> key[l], keptAt |-> now, redeemedAt |-> redeemedAt[l]]}
    /\ st' = [st EXCEPT ![l] = "confirmed"]
    /\ UNCHANGED <<now, madeAt, redeemedAt, key, redeems, made, held, run>>

(* The owner refuses it: the record is removed, and the link stays spent. *)
Reject(l) ==
    /\ IsWaiting(l)
    /\ st' = [st EXCEPT ![l] = "none"]
    /\ UNCHANGED <<now, madeAt, redeemedAt, key, redeems, made, held, run, members>>

----------------------------------------------------------------------------
(* The owner confirms from the client, and the root key asks for presence: the confirmation is held, and signed in
   a run of `agency root-sign`. *)

Hold(l) ==
    /\ IsWaiting(l)
    /\ held' = [l |-> l, k |-> key[l]]
    /\ UNCHANGED <<now, st, madeAt, redeemedAt, key, redeems, made, run, members>>

(* When the root signs it, it is checked again: a claim that no longer waits with that key is dropped. *)
RunCheck ==
    /\ run.pc = "idle"
    /\ held.l # 0
    /\ IF CanHost(held.l, held.k) /\ ~KeyIsMember(held.k)
       THEN run' = [pc |-> "checked", l |-> held.l, k |-> held.k, keptAt |-> 0] /\ UNCHANGED held
       ELSE held' = [l |-> 0, k |-> NoKey] /\ UNCHANGED run
    /\ UNCHANGED <<now, st, madeAt, redeemedAt, key, redeems, made, members>>

(* Once more before the version is published: the person's address becomes the member's sign-in. *)
RunKeep ==
    /\ run.pc = "checked"
    /\ IF CanHost(run.l, run.k)
       THEN run' = [run EXCEPT !.pc = "kept", !.keptAt = now]
       ELSE run' = IdleRun
    /\ UNCHANGED <<now, st, madeAt, redeemedAt, key, redeems, made, held, members>>

(* orgs::publish: the seat is a member. *)
RunPublish ==
    /\ run.pc = "kept"
    /\ members' = members \cup {[l |-> run.l, k |-> run.k, keptAt |-> run.keptAt, redeemedAt |-> redeemedAt[run.l]]}
    /\ run' = [run EXCEPT !.pc = "published"]
    /\ UNCHANGED <<now, st, madeAt, redeemedAt, key, redeems, made, held>>

(* The claim is marked confirmed. It has no end to look at: the root has signed and the version is out. A claim that
   is no longer there to mark ends the run with an error. *)
RunMark ==
    /\ run.pc = "published"
    /\ IF MarkFinds(run.l, run.k)
       THEN st' = [st EXCEPT ![run.l] = "confirmed"] /\ held' = [l |-> 0, k |-> NoKey]
       ELSE UNCHANGED <<st, held>>
    /\ run' = IdleRun
    /\ UNCHANGED <<now, madeAt, redeemedAt, key, redeems, made, members>>

----------------------------------------------------------------------------
(* Time passes, at any moment. *)
Tick ==
    /\ now < MaxNow
    /\ now' = now + 1
    /\ UNCHANGED <<st, madeAt, redeemedAt, key, redeems, made, held, run, members>>

Next ==
    \/ \E l \in Links : SeatInvite(l) \/ ConfirmNow(l) \/ Reject(l) \/ Hold(l)
    \/ \E l \in Links, k \in Keys : Redeem(l, k)
    \/ RunCheck \/ RunKeep \/ RunPublish \/ RunMark
    \/ Tick

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ now \in 0..MaxNow
    /\ \A l \in Links :
         /\ st[l] \in {"none", "open", "redeemed", "confirmed"}
         /\ key[l] \in Keys \cup {NoKey}
         /\ redeems[l] \in 0..1
    /\ run.pc \in {"idle", "checked", "kept", "published"}

(* One waiting claim for a seat: a new link takes the place of the older record. *)
OneWaitingClaimPerSeat ==
    \A l, o \in Links : (l # o /\ SameSeat(l, o)) => ~(IsWaiting(l) /\ IsWaiting(o))

(* A link is redeemed once: its code is spent, and a rejected claim does not open it again. *)
LinkRedeemedOnce == \A l \in Links : redeems[l] <= 1

(* A key is redeemed by one waiting claim at a time: a claim that ended holds none, so another may take the key. *)
NoTwoWaitingClaimsHoldOneKey ==
    \A l, o \in Links : (l # o /\ IsWaiting(l) /\ IsWaiting(o)) => key[l] # key[o]

(* A key is the device of one member the claims made: a claim that took a key the confirmed one of an ended claim
   still holds is not confirmed. *)
NoTwoMembersHoldOneKey == \A m, n \in members : m # n => m.k # n.k

(* A claim makes the seat a member only if it still waited when it was last looked at, before the version was
   published: one that had ended signs nothing. *)
NothingSignedAfterTheEnd == \A m \in members : m.keptAt < m.redeemedAt + Days

(* A member that a claim made is marked confirmed when the run is over, also when the end fell between the
   publish and the mark (the claim is gone only when a new link took its place). *)
MemberIsMarked ==
    run.pc = "idle" => \A m \in members : st[m.l] \in {"confirmed", "none"}

(* What the owner's list and the person's `GET /api/claim` show of a claim is a claim that still lasts. *)
OnlyAClaimThatLastsIsShown ==
    /\ \A l \in Pending : st[l] = "redeemed" /\ ~Ended(l)
    /\ \A l \in Links : Told(l) = "waiting" => st[l] = "redeemed" /\ ~Ended(l)

=============================================================================
