------------------------------ MODULE Sending ------------------------------
(***************************************************************************)
(* One message to an agent, sent from the desktop app (#2717, T4): the     *)
(* provider is asked once for the signature, and every post of the message *)
(* is the signed bytes of that first signature, under its id and its time. *)
(*                                                                         *)
(* Names in this model, and what they are in the code                      *)
(* (desktop/crates/desktop-talk/src/send.rs, `Sending`):                   *)
(*   stage          the variant: "idle" `Idle`, "signing" `Signing`,       *)
(*                  "posting" `Posting`, "taken" `Taken`, "failed"         *)
(*                  `Failed`                                               *)
(*   why            `Failed::why`: "unsigned" is `Failure::Unsigned`, the  *)
(*                  others `Failure::Unposted`: "busy" `Busy`, "silent"    *)
(*                  `NotAnswering`, "refused" `Refused`, "signedOut"       *)
(*                  `SignInGone`, "notAccepted" `DeviceNotAccepted`,       *)
(*                  "notAccount" `NotAccount`, "expired" `Expired`         *)
(*   Write          the person writes in the composer (a `Draft`)          *)
(*   Begin          `Sending::begin`: its `Effect::Ask`                    *)
(*   Signed         `Sending::signed`: its `Effect::Post`, or `Expired`    *)
(*   Unsigned       `Sending::unsigned`                                    *)
(*   Taken, NotTaken  `Sending::posted` with `PostAnswer::Taken` and       *)
(*                  `PostAnswer::Failed`                                   *)
(*   Retry          `Sending::retry`: `Effect::Post` again, or `Expired`   *)
(*   WriteAgain     `Sending::write_again`                                 *)
(*   Finish         `Sending::finished`                                    *)
(*   sends          the send's number, which stands for its id: an id is   *)
(*                  made for each send and `begin` refuses the last one    *)
(*   at, now        `Sending`'s `at` (the time of the send) and the clock; *)
(*                  `Limit` is `MAX_AGE_SECONDS`, `retry`'s `age_seconds`  *)
(*                  is `now - at`                                          *)
(*   sig, signatures  the signed bytes of the send (0 before the provider  *)
(*                  signed) and the signatures the provider made in all    *)
(*   asks, posted, retriedAfter, postedAt  ghosts: the requests the       *)
(*                  provider got, every post as <<id, at, sig>>, the       *)
(*                  failures a retry followed, and the age of the message  *)
(*                  at each post                                           *)
(*                                                                         *)
(* What it leaves out: what the bytes are (`desktop-decide`'s property     *)
(* tests: they are the one `message_body`), the node's side of a copy of   *)
(* the same bytes (the node's own tests), several sends at once (a send    *)
(* under way takes no other), and the words of each failure.               *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSends, MaxNow, Limit

Stages == {"idle", "signing", "posting", "taken", "failed"}
Whys == {"none", "unsigned", "busy", "silent", "refused", "signedOut", "notAccepted", "notAccount", "expired"}
Refusals == {"busy", "silent", "refused", "signedOut", "notAccepted", "notAccount"}

VARIABLES stage, why, draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt

vars == <<stage, why, draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

Init ==
    /\ stage = "idle"
    /\ why = "none"
    /\ draft = "empty"
    /\ sends = 0
    /\ asks = 0
    /\ now = 0
    /\ at = 0
    /\ sig = 0
    /\ signatures = 0
    /\ posted = {}
    /\ retriedAfter = {}
    /\ postedAt = {}

Write ==
    /\ stage = "idle"
    /\ draft = "empty"
    /\ draft' = "written"
    /\ UNCHANGED <<stage, why, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

(* The person sends: a new id, the time of now, and the one request of this send. *)
Begin ==
    /\ stage = "idle"
    /\ draft = "written"
    /\ sends < MaxSends
    /\ sends' = sends + 1
    /\ asks' = asks + 1
    /\ at' = now
    /\ sig' = 0
    /\ stage' = "signing"
    /\ UNCHANGED <<why, draft, now, signatures, posted, retriedAfter, postedAt>>

(* The provider signs: the bytes are kept, and the first post is these bytes, unless the signature comes back past
   the limit: no node takes that message, so nothing is posted and the person writes again. *)
Signed ==
    /\ stage = "signing"
    /\ signatures' = signatures + 1
    /\ sig' = signatures + 1
    /\ IF now - at > Limit
       THEN /\ stage' = "failed"
            /\ why' = "expired"
            /\ UNCHANGED <<posted, postedAt>>
       ELSE /\ stage' = "posting"
            /\ posted' = posted \cup {<<sends, at, signatures + 1>>}
            /\ postedAt' = postedAt \cup {now - at}
            /\ UNCHANGED why
    /\ UNCHANGED <<draft, sends, asks, now, at, retriedAfter>>

(* The provider gives no signature: the person's words are kept, and nobody asks again. *)
Unsigned ==
    /\ stage = "signing"
    /\ stage' = "failed"
    /\ why' = "unsigned"
    /\ UNCHANGED <<draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

Taken ==
    /\ stage = "posting"
    /\ stage' = "taken"
    /\ UNCHANGED <<why, draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

NotTaken ==
    /\ stage = "posting"
    /\ \E reason \in Refusals : why' = reason
    /\ stage' = "failed"
    /\ UNCHANGED <<draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

(* The person asks for the same message to be posted again: only after the node was busy or did not answer, and
   not once it is over the limit; the post is the bytes and the time of the first signature. *)
Retry ==
    /\ stage = "failed"
    /\ why \in {"busy", "silent"}
    /\ retriedAfter' = retriedAfter \cup {why}
    /\ IF now - at > Limit
       THEN /\ why' = "expired"
            /\ UNCHANGED <<stage, posted, postedAt>>
       ELSE /\ stage' = "posting"
            /\ why' = "none"
            /\ posted' = posted \cup {<<sends, at, sig>>}
            /\ postedAt' = postedAt \cup {now - at}
    /\ UNCHANGED <<draft, sends, asks, now, at, sig, signatures>>

(* The person writes again: the words go back to the composer and the id is spent. *)
WriteAgain ==
    /\ stage = "failed"
    /\ stage' = "idle"
    /\ why' = "none"
    /\ UNCHANGED <<draft, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

Finish ==
    /\ stage = "taken"
    /\ stage' = "idle"
    /\ draft' = "empty"
    /\ UNCHANGED <<why, sends, asks, now, at, sig, signatures, posted, retriedAfter, postedAt>>

Tick ==
    /\ now < MaxNow
    /\ now' = now + 1
    /\ UNCHANGED <<stage, why, draft, sends, asks, at, sig, signatures, posted, retriedAfter, postedAt>>

Next ==
    \/ Write \/ Begin \/ Signed \/ Unsigned \/ Taken \/ NotTaken \/ Retry \/ WriteAgain \/ Finish \/ Tick

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ stage \in Stages
    /\ why \in Whys
    /\ draft \in {"written", "empty"}
    /\ sends \in 0..MaxSends
    /\ asks \in 0..MaxSends
    /\ now \in 0..MaxNow
    /\ at \in 0..MaxNow
    /\ sig \in 0..MaxSends
    /\ signatures \in 0..MaxSends
    /\ retriedAfter \subseteq Refusals
    /\ postedAt \subseteq 0..MaxNow

(* The provider is asked once for each send, and never again after a cancel or an error. *)
OneAskPerSend == asks <= sends

(* Every post of a message is signed bytes. *)
PostsAreSigned == \A post \in posted : post[3] # 0

(* Every post of an id has the time and the bytes of the id's first signature: a node takes a copy as the same
   message only when it is the same bytes, and the time is in them. *)
PostsAreTheFirstSignature ==
    \A first, other \in posted : first[1] = other[1] => first[2] = other[2] /\ first[3] = other[3]

(* A message is not posted once it is over the limit of an hour, the first time or again: no node takes it. *)
NoPostAfterTheLimit == \A age \in postedAt : age <= Limit

(* A message is posted again only after the node was busy or did not answer: a refusal, a sign-in that is gone,
   an account the node does not take and an expiry are each the end of that message. *)
ResendOnlyAfterBusyOrSilence == retriedAfter \subseteq {"busy", "silent"}

(* A cancel or a failure keeps what was written: only a taken message empties the composer. *)
DraftKept == draft = "empty" => stage = "idle"

=============================================================================
