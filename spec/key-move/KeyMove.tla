------------------------------ MODULE KeyMove ------------------------------
(***************************************************************************)
(* Moving this phone's device key to a new one (#2282, part of #2170): the *)
(* new key is made and kept apart, the old key adds it, the new key        *)
(* becomes the one in use, the old key removes itself, and the old handle  *)
(* is deleted last.                                                        *)
(*                                                                         *)
(* The steps, and what the app may do at each one, are read from what the  *)
(* Keychain holds and from the node's version: the app keeps nothing else, *)
(* so a launch after any stop goes on from where the two say it stands.    *)
(* That is why the actions below have no program counter.                  *)
(*                                                                         *)
(* Names in this model, and what they are in the code:                     *)
(*   Orgs           S: the orgs that list the old key when the move starts *)
(*                  (`DeviceList.orgs` of `KeyMover.move`)                 *)
(*   oldHandle      the old key's handle in the Keychain (the account the  *)
(*                  loader looks at); `KeyMoveVault.deleteEarlierKey`      *)
(*                  takes it away                                          *)
(*   newHandle      the new key: "none" before `stageNewKey`, "staged"     *)
(*                  under the account the loader does not look at,         *)
(*                  "inuse" once `promoteStagedKey` has moved it to the    *)
(*                  account the loader looks at first                      *)
(*   Loaded         `KeyLoader`: the key a launch signs with               *)
(*   made           how many keys `stageNewKey` has made (a ghost: the     *)
(*                  third key of a relaunch is the failure it counts)      *)
(*   node[o]        the node's version of org o, as `node.devices()`       *)
(*                  reads it: the old key is "listed" or "revoked"; the    *)
(*                  new key is "absent", "listed" or "revoked"             *)
(*   addReq[o]      the old key's signed addition of the new key:          *)
(*                  "outbox" while only the app has it (`DeviceAdder.add`  *)
(*                  signs it and the outbox sends it), "held" once the     *)
(*                  node answered 2xx and has not put it into a version    *)
(*                  (it waits for the root's presence)                     *)
(*   rmReq[o]       the same for the old key's signed removal of itself    *)
(*                  (`DeviceRemover.remove`)                               *)
(*   oldUsable      the old key can sign: it cannot while Face ID is       *)
(*                  locked out or after the faces changed                  *)
(*   others         which key another device, or the terminal, removed     *)
(*                  from the node's list meanwhile (a ghost: what the      *)
(*                  move cannot be asked to survive is not its failure)    *)
(*   Crash          the app stops: what only its memory held (a request    *)
(*                  not yet sent) is lost, the Keychain and the node stay  *)
(*   OtherAddsNew   `agency device-add`, or another device, adds the       *)
(*                  staged key: the way on when the old key cannot sign    *)
(*                                                                         *)
(* What it leaves out: signatures (a request of a key the node no longer   *)
(* lists is refused, as the node refuses a revoked key's envelope), the    *)
(* decisions the old key has signed and not delivered (the move refuses    *)
(* to start while there are some, and the order test of AgencyModel pins   *)
(* that), which request is the staged key's (a byte-for-byte match, also   *)
(* a test), an org that lists the old key only after the move started (the *)
(* code reads the node's version again before it deletes the handle), what *)
(* the Secure Enclave enforces, and time.                                  *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Orgs    \* S: more than one org is what the all-of-S guards are for

VARIABLES oldHandle, newHandle, made, node, addReq, rmReq, oldUsable, others

vars == <<oldHandle, newHandle, made, node, addReq, rmReq, oldUsable, others>>

Requests == {"none", "outbox", "held"}

(* The key a launch signs with: the new one only from the account the loader looks at. *)
Loaded ==
    IF newHandle = "inuse" THEN "new"
    ELSE IF oldHandle THEN "old"
    ELSE "none"

TypeOK ==
    /\ oldHandle \in BOOLEAN
    /\ newHandle \in {"none", "staged", "inuse"}
    /\ made \in 0..2
    /\ node \in [Orgs -> [old: {"listed", "revoked"}, new: {"absent", "listed", "revoked"}]]
    /\ addReq \in [Orgs -> Requests]
    /\ rmReq \in [Orgs -> Requests]
    /\ oldUsable \in BOOLEAN
    /\ others \in {"none", "old", "new"}

Init ==
    /\ oldHandle = TRUE
    /\ newHandle = "none"
    /\ made = 0
    /\ node = [o \in Orgs |-> [old |-> "listed", new |-> "absent"]]
    /\ addReq = [o \in Orgs |-> "none"]
    /\ rmReq = [o \in Orgs |-> "none"]
    /\ oldUsable = TRUE
    /\ others = "none"

----------------------------------------------------------------------------
(* The app. Each action reads only the Keychain and the node's version. *)

(* stageNewKey: a key staged by an earlier try is the one returned, so a relaunch makes no third key. *)
Stage ==
    /\ newHandle = "none"
    /\ made < 2
    /\ oldHandle
    /\ newHandle' = "staged"
    /\ made' = made + 1
    /\ UNCHANGED <<oldHandle, node, addReq, rmReq, oldUsable, others>>

(* The old key signs the addition of the staged key where the node lists the old key and not yet the new one. *)
SendAdd(o) ==
    /\ newHandle = "staged"
    /\ oldHandle
    /\ oldUsable
    /\ node[o].old = "listed"
    /\ node[o].new = "absent"
    /\ addReq[o] = "none"
    /\ addReq' = [addReq EXCEPT ![o] = "outbox"]
    /\ UNCHANGED <<oldHandle, newHandle, made, node, rmReq, oldUsable, others>>

(* promoteStagedKey: only when the node's version lists the new key in every org of S. *)
Promote ==
    /\ newHandle = "staged"
    /\ \A o \in Orgs : node[o].new = "listed"
    /\ newHandle' = "inuse"
    /\ UNCHANGED <<oldHandle, made, node, addReq, rmReq, oldUsable, others>>

(* The old key signs its own removal where the node still lists it; the new key is the one in use by now. *)
SendRemove(o) ==
    /\ newHandle = "inuse"
    /\ oldHandle
    /\ oldUsable
    /\ node[o].old = "listed"
    /\ rmReq[o] = "none"
    /\ rmReq' = [rmReq EXCEPT ![o] = "outbox"]
    /\ UNCHANGED <<oldHandle, newHandle, made, node, addReq, oldUsable, others>>

(* deleteEarlierKey: only when the node's version shows the old key removed in every org of S. A request that was sent,
   answered or held does not count, and neither does the old key being unable to sign. *)
DeleteOld ==
    /\ oldHandle
    /\ newHandle = "inuse"
    /\ \A o \in Orgs : node[o].old = "revoked"
    /\ oldHandle' = FALSE
    /\ UNCHANGED <<newHandle, made, node, addReq, rmReq, oldUsable, others>>

----------------------------------------------------------------------------
(* The outbox and the node. *)

DeliverAdd(o) ==
    /\ addReq[o] = "outbox"
    /\ addReq' = [addReq EXCEPT ![o] = "held"]
    /\ UNCHANGED <<oldHandle, newHandle, made, node, rmReq, oldUsable, others>>

DeliverRemove(o) ==
    /\ rmReq[o] = "outbox"
    /\ rmReq' = [rmReq EXCEPT ![o] = "held"]
    /\ UNCHANGED <<oldHandle, newHandle, made, node, addReq, oldUsable, others>>

(* The node puts the addition into a version, or refuses it because the key that signed it is no longer listed. *)
NodeTakesAdd(o) ==
    /\ addReq[o] = "held"
    /\ addReq' = [addReq EXCEPT ![o] = "none"]
    /\ node' = [node EXCEPT ![o] =
                    IF node[o].old = "listed" /\ node[o].new = "absent"
                    THEN [node[o] EXCEPT !.new = "listed"]
                    ELSE node[o]]
    /\ UNCHANGED <<oldHandle, newHandle, made, rmReq, oldUsable, others>>

NodeTakesRemove(o) ==
    /\ rmReq[o] = "held"
    /\ rmReq' = [rmReq EXCEPT ![o] = "none"]
    /\ node' = [node EXCEPT ![o] = [node[o] EXCEPT !.old = "revoked"]]
    /\ UNCHANGED <<oldHandle, newHandle, made, addReq, oldUsable, others>>

(* The app stops: a request only its memory held is lost. *)
Crash ==
    /\ addReq' = [o \in Orgs |-> IF addReq[o] = "outbox" THEN "none" ELSE addReq[o]]
    /\ rmReq' = [o \in Orgs |-> IF rmReq[o] = "outbox" THEN "none" ELSE rmReq[o]]
    /\ UNCHANGED <<oldHandle, newHandle, made, node, oldUsable, others>>

----------------------------------------------------------------------------
(* The world. *)

(* Face ID locks out, or the faces change: the old key cannot sign from now on. *)
Lockout ==
    /\ oldUsable
    /\ oldUsable' = FALSE
    /\ UNCHANGED <<oldHandle, newHandle, made, node, addReq, rmReq, others>>

(* Another device, or the terminal, adds the staged key: the way on when the old key cannot sign. *)
OtherAddsNew(o) ==
    /\ newHandle # "none"
    /\ node[o].old = "listed"
    /\ node[o].new = "absent"
    /\ node' = [node EXCEPT ![o] = [node[o] EXCEPT !.new = "listed"]]
    /\ UNCHANGED <<oldHandle, newHandle, made, addReq, rmReq, oldUsable, others>>

(* Another device removes one of the two keys, never both: a person who removes both has chosen to. *)
OtherRemovesOld(o) ==
    /\ others # "new"
    /\ node[o].old = "listed"
    /\ node' = [node EXCEPT ![o] = [node[o] EXCEPT !.old = "revoked"]]
    /\ others' = "old"
    /\ UNCHANGED <<oldHandle, newHandle, made, addReq, rmReq, oldUsable>>

OtherRemovesNew(o) ==
    /\ others # "old"
    /\ node[o].new = "listed"
    /\ node' = [node EXCEPT ![o] = [node[o] EXCEPT !.new = "revoked"]]
    /\ others' = "new"
    /\ UNCHANGED <<oldHandle, newHandle, made, addReq, rmReq, oldUsable>>

Next ==
    \/ Stage
    \/ Promote
    \/ DeleteOld
    \/ Crash
    \/ Lockout
    \/ \E o \in Orgs :
        \/ SendAdd(o)
        \/ DeliverAdd(o)
        \/ NodeTakesAdd(o)
        \/ SendRemove(o)
        \/ DeliverRemove(o)
        \/ NodeTakesRemove(o)
        \/ OtherAddsNew(o)
        \/ OtherRemovesOld(o)
        \/ OtherRemovesNew(o)

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* The properties (P4 of #2170). *)

(* P4.1: the old handle is deleted only when the node's version shows the old key removed in every org of S. *)
OldKeptWhileListed ==
    ~oldHandle => \A o \in Orgs : node[o].old = "revoked"

(* P4.2: the new key is never the one a launch signs with before the node's version has taken it in every org of S
   (it may have been removed from the list since, by another device). *)
NewNeverLoadedBeforeAdded ==
    Loaded = "new" => \A o \in Orgs : node[o].new # "absent"

(* P4.3: while no other device has removed a key, the key a launch signs with is listed in every org of S: there is no
   moment when the phone has no key the node knows. *)
SomeKeyAlways ==
    others = "none" =>
        \A o \in Orgs :
            \/ Loaded = "old" /\ node[o].old = "listed"
            \/ Loaded = "new" /\ node[o].new = "listed"

(* P4.5: a launch after any stop makes no third key: one new key is made, whatever the stops. *)
OneNewKey == made <= 1

=============================================================================
