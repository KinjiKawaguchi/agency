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
(*                  "sending", "kept" `Stage::Kept`, "sent"                *)
(*   Send           `Deciding::send`: `prepare` from the box, on the       *)
(*                  explanation the person read (`Prepared::read`)         *)
(*   Ask            `Deciding::ask_presence`: the one `SignRequest` of a   *)
(*                  prepared decision                                      *)
(*   Answer...      `Deciding::answered` with the provider's `Outcome`:    *)
(*                  a signature (`complete` made a document) or none       *)
(*   Rewrite, Poll, Close  `Deciding::read`: a read with a rewritten       *)
(*                  explanation, a read that finds no change, and a read   *)
(*                  without the request                                    *)
(*   ReadIt         `Deciding::read_explanation`                           *)
(*   Sending, Sent  `Deciding::sending` and `Deciding::sent`               *)
(*   Refused, Unanswered  `Deciding::sent` with a failure that is final    *)
(*                  (`SendFailure::is_final`), and with any other          *)
(*   SendAgain      `Deciding::sending` of a kept decision                 *)
(*   GiveUp         `Deciding::decide_anew`: the person gives up a kept    *)
(*                  decision that the app cannot send again, and is back   *)
(*                  in the box                                             *)
(*   Relist         the node's list is read for the key that the app       *)
(*                  signs with (`resend_where_listed`): the org lists      *)
(*                  the key that signed the kept decision, or does not.    *)
(*                  Or another key signs from now on, and no list was      *)
(*                  read for it (`set_signing`)                            *)
(*   Restart        the app ends and starts again: a box is kept again from *)
(*                  its envelope on disk (`Deciding::kept`)                *)
(*   TakesOver      a read finds on disk an envelope that another process   *)
(*                  of the app signed, and it takes the open box, with     *)
(*                  what the person read there (`Deciding::in_place_of`)   *)
(*   LogRefuses     the decision log says that the team refused a decision  *)
(*                  the home node had taken (`Decisions::after_read`)      *)
(*   disk           whether the envelope is on disk (`KeptStore`, written   *)
(*                  and dropped by `post_kept`)                            *)
(*   listed         what the app knows of the key that signed the kept     *)
(*                  decision: "yes", it may send the decision again (the   *)
(*                  key signs still, or the org lists it); "no", a list    *)
(*                  was read and the org does not list it                  *)
(*                  (`InboxView::is_ended`); "unread", no list was read    *)
(*                  (`is_signer_listed` is none)                           *)
(*   open           ghost: the documents signed for the request that the   *)
(*                  node has neither taken nor refused, without those the  *)
(*                  person gave up                                         *)
(*   early          ghost: the person gave up a document that no list      *)
(*                  read said the app cannot send                          *)
(*   rev, seen      the explanation now (`Decidable::explanation`), and    *)
(*                  the one the person read (`Deciding::read`)             *)
(*   prepRev        the explanation a prepared decision was made on        *)
(*   stale          `AwaitingPresence::is_stale`                           *)
(*   forced         `is_confirmation_forced`                               *)
(*   readUnconfirmed  ghost: the person read a rewritten explanation and   *)
(*                  has confirmed no send since                            *)
(*   sends, asks    ghost counters: the person's sends that prepared a     *)
(*                  decision, and the requests the provider got            *)
(*   docRev, answeredOn  ghost: the explanation a document was prepared    *)
(*                  on, and the one that was current when the provider     *)
(*                  answered with its signature                            *)
(*                                                                         *)
(* What it leaves out: the bytes (P4 and P5 are property tests over the    *)
(* code), the silent flag (a test with the recording fake provider), the   *)
(* low s (P6), what the person writes (the draft is "written" until a      *)
(* decision is sent), several requests at once, time, a disk that cannot   *)
(* be written (the decision is then held in memory only), and the         *)
(* decision log, which also settles a kept decision.                      *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS MaxRev, MaxSends

Stages == {"reviewing", "held", "gone", "confirming", "prepared", "awaiting", "signed", "sending", "kept", "sent"}
Unsigned == {"reviewing", "held", "confirming", "prepared"}
Lists == {"yes", "no", "unread"}
Signed == {"signed", "sending", "kept", "sent"}

VARIABLES stage, draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk, shown, listed, early

vars == <<stage, draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk, shown, listed, early>>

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
    /\ readUnconfirmed = FALSE
    /\ open = 0
    /\ disk = FALSE
    /\ shown = 1
    /\ listed = "yes"
    /\ early = FALSE

(* The person sends from the box: confirmed first when their setting asks it, or when they read a changed one and
   have confirmed no send since. *)
Send ==
    /\ stage = "reviewing"
    /\ sends < MaxSends
    /\ sends' = sends + 1
    /\ prepRev' = seen
    /\ \E ask \in BOOLEAN : stage' = IF ask \/ forced THEN "confirming" ELSE "prepared"
    /\ UNCHANGED <<draft, rev, seen, stale, forced, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* Only confirming spends a confirmation that reading a changed explanation asked for. *)
Confirm ==
    /\ stage = "confirming"
    /\ stage' = "prepared"
    /\ forced' = FALSE
    /\ readUnconfirmed' = FALSE
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, sends, asks, docRev, answeredOn, open, disk>>

Cancel ==
    /\ stage = "confirming"
    /\ stage' = "reviewing"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The one request of a prepared decision. *)
Ask ==
    /\ stage = "prepared"
    /\ stage' = "awaiting"
    /\ stale' = FALSE
    /\ asks' = asks + 1
    /\ UNCHANGED <<draft, rev, seen, prepRev, forced, sends, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The provider answers with a signature: a document, unless the explanation changed meanwhile. *)
AnswerSigned ==
    /\ stage = "awaiting"
    /\ IF stale
       THEN stage' = "held" /\ UNCHANGED <<docRev, answeredOn, open>>
       ELSE stage' = "signed" /\ docRev' = prepRev /\ answeredOn' = rev /\ open' = open + 1
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, readUnconfirmed, disk>>

(* The provider answers with no signature (a cancel, an error, a lost key): back to the box, no retry. *)
AnswerNone ==
    /\ stage = "awaiting"
    /\ stage' = IF stale THEN "held" ELSE "reviewing"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The team's runtime rewrites the explanation, and the app reads it. *)
Rewrite ==
    /\ rev < MaxRev
    /\ rev' = rev + 1
    /\ IF stage = "awaiting"
       THEN stale' = TRUE /\ UNCHANGED stage
       ELSE /\ stage' = IF stage \in Unsigned THEN "held" ELSE stage
            /\ UNCHANGED stale
    /\ UNCHANGED <<draft, seen, prepRev, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The request is no longer open. *)
Close ==
    /\ stage \notin Signed \cup {"gone"}
    /\ stage' = "gone"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The person reads the changed explanation: it is the one decisions are made on, and the next send is confirmed. *)
ReadIt ==
    /\ stage = "held"
    /\ stage' = "reviewing"
    /\ seen' = rev
    /\ forced' = TRUE
    /\ readUnconfirmed' = TRUE
    /\ UNCHANGED <<draft, rev, prepRev, stale, sends, asks, docRev, answeredOn, open, disk>>

(* A read that finds the explanation as it was: the box held for a rewrite opens only when the explanation is again
   the one the person read. *)
Poll ==
    /\ stage' = IF stage = "held" /\ rev = seen THEN "reviewing" ELSE stage
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The envelope is written before it is posted. *)
Sending ==
    /\ stage = "signed"
    /\ stage' = "sending"
    /\ disk' = TRUE
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open>>

Sent ==
    /\ stage = "sending"
    /\ stage' = "sent"
    /\ draft' = "empty"
    /\ open' = open - 1
    /\ disk' = FALSE
    /\ UNCHANGED <<rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed>>

(* The node refused the decision, which is final: back to the box with what was written, held when the explanation was
   rewritten while the decision was being sent. *)
Refused ==
    /\ stage = "sending"
    /\ stage' = IF rev = seen THEN "reviewing" ELSE "held"
    /\ open' = open - 1
    /\ disk' = FALSE
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed>>

(* No final answer: the node may have it, so the document is kept. *)
Unanswered ==
    /\ stage = "sending"
    /\ stage' = "kept"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The person sends the kept document again: the provider is not asked. *)
SendAgain ==
    /\ stage = "kept"
    /\ listed = "yes"
    /\ stage' = "sending"
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* The person gives up a document that the app cannot send again. The node may have it, and refuses a second decision then; the app
   never posts it any more. The box is as after a refusal. *)
GiveUp ==
    /\ stage = "kept"
    /\ listed = "no"
    /\ stage' = IF seen = rev THEN "reviewing" ELSE "held"
    /\ disk' = FALSE
    /\ open' = open - 1
    /\ early' = (early \/ listed /= "no")
    /\ UNCHANGED <<draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, listed>>

(* Another key takes the place of the one that signed, or a list is read for it, with the key that signed or without it. *)
Relist ==
    /\ listed' \in Lists \ {listed}
    /\ UNCHANGED <<stage, draft, rev, seen, prepRev, stale, forced, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk, early>>

(* The app ends and starts again. What was only in memory is gone, a signed document that was never posted with it; an
   envelope on disk comes back as a kept one, and the box shows the explanation as it is now. *)
Restart ==
    /\ stage \notin {"sent", "gone"}
    /\ stage' = IF disk THEN "kept" ELSE "reviewing"
    /\ open' = IF stage = "signed" THEN open - 1 ELSE open
    /\ seen' = rev
    /\ stale' = FALSE
    /\ forced' = FALSE
    /\ readUnconfirmed' = FALSE
    /\ UNCHANGED <<draft, rev, prepRev, sends, asks, docRev, answeredOn, disk>>

(* The team refuses a decision that the home node had taken: the box is open again, and what the person read stays what
   they read. *)
LogRefuses ==
    /\ stage = "sent"
    /\ stage' = IF rev = seen THEN "reviewing" ELSE "held"
    /\ draft' = "written"
    /\ seen' = seen
    /\ forced' = forced
    /\ UNCHANGED <<rev, prepRev, stale, sends, asks, docRev, answeredOn, readUnconfirmed, open, disk>>

(* Another process's envelope takes a box with nothing signed. What the person read stays what they read, and the
   confirmation it asked for stays asked. *)
TakesOver ==
    /\ stage \in {"reviewing", "held"}
    /\ open = 0
    /\ stage' = "kept"
    /\ open' = 1
    /\ disk' = TRUE
    /\ seen' = seen
    /\ forced' = forced
    /\ UNCHANGED <<draft, rev, prepRev, stale, sends, asks, docRev, answeredOn, readUnconfirmed>>

(* `shown` is the ghost of what the person was told the explanation is: it moves only when they read it in the box, and
   when the app starts again and shows the box anew. *)
Next ==
    \/ /\ \/ Send \/ Confirm \/ Cancel \/ Ask \/ AnswerSigned \/ AnswerNone
          \/ Rewrite \/ Poll \/ Close \/ Sending \/ Sent \/ Refused \/ Unanswered \/ SendAgain
          \/ TakesOver \/ LogRefuses
       /\ UNCHANGED <<shown, listed, early>>
    \/ /\ ReadIt \/ Restart
       /\ shown' = rev
       /\ UNCHANGED <<listed, early>>
    \/ /\ GiveUp \/ Relist
       /\ UNCHANGED shown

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
    /\ readUnconfirmed \in BOOLEAN
    /\ open \in 0..MaxSends
    /\ disk \in BOOLEAN
    /\ shown \in 1..MaxRev
    /\ listed \in Lists
    /\ early \in BOOLEAN

(* Every signature follows one send by the person: the provider is asked at most once for each, and never again
   after a cancel or an error. *)
OneAskPerSend == asks <= sends

(* What is signed is what was read: a document's decision was prepared on the explanation that was still the current
   one when the provider answered, so a rewrite between preparation and presence signs nothing that is sent. *)
SignedOnWhatWasRead == stage \in Signed => docRev = answeredOn

(* A cancel or a failure keeps what was written: only a sent decision empties the box. *)
DraftKept == draft = "empty" => stage = "sent"

(* After the person read a rewritten explanation, nothing goes to the key until a send is confirmed. *)
ConfirmedAfterRead == readUnconfirmed => stage \notin {"prepared", "awaiting", "signed"}

(* A decision is prepared on the explanation the person was told of, also in a box a kept decision took for a while. *)
PreparedOnWhatWasShown == stage \in {"confirming", "prepared", "awaiting"} => prepRev = shown

(* While the node may have a decision of the request, no other one is signed for it, unless the person gave that one up. *)
OneOpenDecision == open <= 1

(* A decision that the node may have is given up only where a list that was read lacks the key that signed it, so that the app cannot
   send it again. Where no list was read it may still go again, and stays. *)
GivenUpOnlyWhereUnlisted == ~early

(* A posted envelope with no final answer is on disk, and nothing else is. *)
OnDiskWhileUnanswered == disk <=> stage \in {"sending", "kept"}

=============================================================================
