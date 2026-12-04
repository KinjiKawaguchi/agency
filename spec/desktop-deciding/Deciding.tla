------------------------------ MODULE Deciding ------------------------------
(***************************************************************************)
(* One decision of the desktop app, from the box to the home node, signed *)
(* by the app's device key in the platform's provider, which asks for the *)
(* person's presence for each signature (#2138, P1).                       *)
(*                                                                         *)
(* Names in this model, and what they are in the code                      *)
(* (desktop/crates/desktop-decide):                                        *)
(*   stage          `Deciding::stage`: "reviewing" is `Stage::Reviewing`   *)
(*                  (a cancel, a provider error and a send that failed     *)
(*                  come back to it, with a notice), "held" `Stage::Held`, *)
(*                  "gone" `Stage::Gone`, "confirming", "prepared",        *)
(*                  "awaiting" `Stage::AwaitingPresence`, "signed",        *)
(*                  "sending", "sent"                                      *)
(*   Send           `Deciding::send`: `prepare` from the box, on the       *)
(*                  explanation the person read (`Prepared::read`)         *)
(*   Ask            `Deciding::ask_presence`: the one `SignRequest` of a   *)
(*                  prepared decision                                      *)
(*   Answer...      `Deciding::answered` with the provider's `Outcome`:    *)
(*                  a signature (`complete` made a document) or none       *)
(*   Rewrite, Close `Deciding::read`: a read with a rewritten explanation, *)
(*                  and a read without the request                         *)
(*   ReadIt         `Deciding::read_explanation`                           *)
(*   Sending, Sent  `Deciding::sending` and `Deciding::sent`               *)
(*   rev, seen      the explanation now (`Decidable::explanation`), and    *)
(*                  the one the person read (`Deciding::read`)             *)
(*   prepRev        the explanation a prepared decision was made on        *)
(*   stale          `AwaitingPresence::is_stale`                           *)
(*   forced         `is_confirmation_forced`                               *)
(*   sends, asks    ghost counters: the person's sends that prepared a     *)
(*                  decision, and the requests the provider got            *)
(*   docRev, answeredOn  ghost: the explanation a document was prepared    *)
(*                  on, and the one that was current when the provider     *)
(*                  answered with its signature                            *)
(*                                                                         *)
(* What it leaves out: the bytes (P4 and P5 are property tests over the    *)
(* code), the silent flag (a test with the recording fake provider), the   *)
(* low s (P6), what the person writes (the draft is "written" until a      *)
(* decision is sent), several requests at once, and time.                  *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS MaxRev, MaxSends

Stages == {"reviewing", "held", "gone", "confirming", "prepared", "awaiting", "signed", "sending", "sent"}
Unsigned == {"reviewing", "held", "confirming", "prepared"}
Signed == {"signed", "sending", "sent"}

VARIABLES stage, draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn

vars == <<stage, draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

Init ==
    /\ stage = "reviewing"
    /\ draft = "written"
    /\ rev = 1
    /\ seen = 1
    /\ prepRev = 0
    /\ stale = FALSE
    /\ forced = FALSE
    /\ sends = 0
    /\ asks = 0
    /\ docRev = 0
    /\ answeredOn = 0

(* The person sends from the box: confirmed first when their setting asks it, or after reading a changed one. *)
Send ==
    /\ stage = "reviewing"
    /\ sends < MaxSends
    /\ sends' = sends + 1
    /\ prepRev' = seen
    /\ \E ask \in BOOLEAN :
         IF ask \/ forced
         THEN stage' = "confirming" /\ forced' = FALSE
         ELSE stage' = "prepared" /\ UNCHANGED forced
    /\ UNCHANGED <<draft, rev, seen, stale, asks, docRev, answeredOn>>

Confirm ==
    /\ stage = "confirming"
    /\ stage' = "prepared"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

Cancel ==
    /\ stage = "confirming"
    /\ stage' = "reviewing"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

(* The one request of a prepared decision. *)
Ask ==
    /\ stage = "prepared"
    /\ stage' = "awaiting"
    /\ stale' = FALSE
    /\ asks' = asks + 1
    /\ UNCHANGED <<draft, rev, seen, prepRev, forced, sends, docRev, answeredOn>>

(* The provider answers with a signature: a document, unless the explanation changed meanwhile. *)
AnswerSigned ==
    /\ stage = "awaiting"
    /\ IF stale
       THEN stage' = "held" /\ UNCHANGED <<docRev, answeredOn>>
       ELSE stage' = "signed" /\ docRev' = prepRev /\ answeredOn' = rev
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks>>

(* The provider answers with no signature (a cancel, an error, a lost key): back to the box, no retry. *)
AnswerNone ==
    /\ stage = "awaiting"
    /\ stage' = IF stale THEN "held" ELSE "reviewing"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

(* The team's runtime rewrites the explanation, and the app reads it. *)
Rewrite ==
    /\ rev < MaxRev
    /\ rev' = rev + 1
    /\ IF stage = "awaiting"
       THEN stale' = TRUE /\ UNCHANGED stage
       ELSE /\ stage' = IF stage \in Unsigned THEN "held" ELSE stage
            /\ UNCHANGED stale
    /\ UNCHANGED <<draft, seen, prepRev, forced, sends, asks, docRev, answeredOn>>

(* The request is no longer open. *)
Close ==
    /\ stage \notin Signed \cup {"gone"}
    /\ stage' = "gone"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

(* The person reads the changed explanation: it is the one decisions are made on, and the next send is confirmed. *)
ReadIt ==
    /\ stage = "held"
    /\ stage' = "reviewing"
    /\ seen' = rev
    /\ forced' = TRUE
    /\ UNCHANGED <<draft, rev, prepRev, stale, sends, asks, docRev, answeredOn>>

Sending ==
    /\ stage = "signed"
    /\ stage' = "sending"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

Sent ==
    /\ stage = "sending"
    /\ stage' = "sent"
    /\ draft' = "empty"
    /\ UNCHANGED <<rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

(* The home node could not be reached, or refused: back to the box with what was written, held when the
   explanation was rewritten while the decision was being sent. *)
NotSent ==
    /\ stage = "sending"
    /\ stage' = IF rev = seen THEN "reviewing" ELSE "held"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn>>

Next ==
    \/ Send \/ Confirm \/ Cancel \/ Ask \/ AnswerSigned \/ AnswerNone
    \/ Rewrite \/ Close \/ ReadIt \/ Sending \/ Sent \/ NotSent

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ stage \in Stages
    /\ draft \in {"written", "empty"}
    /\ rev \in 1..MaxRev
    /\ seen \in 1..MaxRev
    /\ prepRev \in 0..MaxRev
    /\ stale \in BOOLEAN
    /\ forced \in BOOLEAN
    /\ sends \in 0..MaxSends
    /\ asks \in Nat
    /\ docRev \in 0..MaxRev
    /\ answeredOn \in 0..MaxRev

(* Every signature follows one send by the person: the provider is asked at most once for each, and never again
   after a cancel or an error. *)
OneAskPerSend == asks <= sends

(* What is signed is what was read: a document's decision was prepared on the explanation that was still the current
   one when the provider answered, so a rewrite between preparation and presence signs nothing that is sent. *)
SignedOnWhatWasRead == stage \in Signed => docRev = answeredOn

(* A cancel or a failure keeps what was written: only a sent decision empties the box. *)
DraftKept == draft = "empty" => stage = "sent"

=============================================================================
