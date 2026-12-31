------------------------------ MODULE AnswerOrder ------------------------------
(***************************************************************************)
(* The answers an app keeps until its home node has taken them (#5507): a  *)
(* comment and then a decision on one request reach the node in the order  *)
(* they were written. Three answers to one request and one to another are  *)
(* enough. A post may be taken and its reply lost, the app may be stopped  *)
(* and opened again, and the sign-in may end and come back.                *)
(*                                                                         *)
(* Names in this model, and what they are in the code (web:                *)
(* web/src/entities/outbox/; iPhone:                                       *)
(* AgencyModel/Desk/Outbox/KeptOutbox.swift;                               *)
(* Android: app/decisions/DecisionOutbox.kt):                              *)
(*   an answer      an entry of kind `answer`; a `PendingDecision` with an *)
(*                  `answeredID` (a comment or a decision of a request); a *)
(*                  `KeptDecision`                                         *)
(*   RequestOf      `itemKey`; `answeredID`; `response.key`                *)
(*   kept           the kept list, `entries`: a place in it is "written    *)
(*                  before", never a time of the device's clock            *)
(*   phase          web `phase`; iPhone: "failed" is a final `failure`,    *)
(*                  "retrying" a `nextAttemptAt` to come, "sending" else   *)
(*                  On Android the `result`: "failed" is one that is not   *)
(*                  `Retryable`                                            *)
(*   Held           `isHeld` (web entry.ts; KeptOutbox; DecisionOutbox)    *)
(*   Try            web `dueEntries` and `attempt`, at most `Places`       *)
(*                  (`MOST_IN_FLIGHT`) at once; iPhone `pass` and `send`,  *)
(*                  one at a time and in the order kept; Android `submit`  *)
(*                  and `attempt`, one at a time by the gate, a held one   *)
(*                  waiting for a change                                   *)
(*   Taken          a 2xx: the entry leaves the list                       *)
(*   Refused        a final refusal (`afterFailure`, `recordFailure`)      *)
(*   NoReply        a try to be made again: the node may have the post      *)
(*   NotSignedIn    the try that finds the sign-in gone                    *)
(*   Wake           the wait is over: the timer, "Send again", the page    *)
(*                  opened                                                 *)
(*   Age            past the protocol's age of a decision (7 days):        *)
(*                  `isExpiredDecision`, `isPastMaxAge`                    *)
(*   Discard        `discard`: only of one that stopped                    *)
(*   atNode         the answers the home node has                          *)
(*                                                                         *)
(* Assumed: a post that got no reply arrives before the answer is posted   *)
(* again or is over its age, or never; the node knows a second copy by its *)
(* id. For progress: a try that can be made is made, a post is answered, a *)
(* wait ends, time passes and a lost sign-in comes back.                   *)
(*                                                                         *)
(* Left out: other kinds of entry (a priority, a new ticket, a message),   *)
(* which wait for nothing; two tabs, or the app and its background run,    *)
(* that write the kept list at once; the order the node's own outbox keeps *)
(* (#5510). On Android, "Discard" of an answer that waits for the sign-in  *)
(* (nothing is under way then) and the removal of all answers of a key     *)
(* that is no longer paired.                                               *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Places, MaxRestarts, MaxSignOuts

(* 1, 2 and 3 answer one request, written in that order; 4 answers another. *)
Answers == 1..4
RequestOf(a) == IF a <= 3 THEN "one" ELSE "other"
Earlier(a) == {b \in Answers : b < a /\ RequestOf(b) = RequestOf(a)}

VARIABLES kept, written, phase, old, inFlight, atNode, discarded, isSignedIn, restarts, signOuts

vars == <<kept, written, phase, old, inFlight, atNode, discarded, isSignedIn, restarts, signOuts>>

KeptSet == {kept[i] : i \in 1..Len(kept)}
Ahead(a) == {kept[i] : i \in {j \in 1..Len(kept) : \E k \in 1..Len(kept) : kept[k] = a /\ j < k}}
Held(a) == \E b \in Ahead(a) : RequestOf(b) = RequestOf(a) /\ phase[b] # "failed"
Due(a) == a \notin inFlight /\ phase[a] = "sending"
Without(a) == SelectSeq(kept, LAMBDA b : b # a)

(* What may be tried now: the held ones are left out before the places are given. *)
Free == SelectSeq(kept, LAMBDA a : Due(a) /\ ~Held(a))
Room == Places - Cardinality(inFlight)
Chosen == {Free[i] : i \in {j \in 1..Len(Free) : j <= Room}}

Init ==
    /\ kept = <<>>
    /\ written = {}
    /\ phase = [a \in Answers |-> "sending"]
    /\ old = {}
    /\ inFlight = {}
    /\ atNode = {}
    /\ discarded = {}
    /\ isSignedIn = TRUE
    /\ restarts = 0
    /\ signOuts = 0

Write(a) ==
    /\ a \notin written
    /\ Earlier(a) \subseteq written
    /\ written' = written \cup {a}
    /\ kept' = Append(kept, a)
    /\ UNCHANGED <<phase, old, inFlight, atNode, discarded, isSignedIn, restarts, signOuts>>

(* An answer over its age is not posted: it stops. *)
Try(a) ==
    /\ isSignedIn
    /\ a \in Chosen
    /\ IF a \in old
       THEN /\ phase' = [phase EXCEPT ![a] = "failed"]
            /\ UNCHANGED inFlight
       ELSE /\ inFlight' = inFlight \cup {a}
            /\ UNCHANGED phase
    /\ UNCHANGED <<kept, written, old, atNode, discarded, isSignedIn, restarts, signOuts>>

Taken(a) ==
    /\ a \in inFlight
    /\ atNode' = atNode \cup {a}
    /\ kept' = Without(a)
    /\ inFlight' = inFlight \ {a}
    /\ UNCHANGED <<written, phase, old, discarded, isSignedIn, restarts, signOuts>>

Refused(a) ==
    /\ a \in inFlight
    /\ a \notin atNode
    /\ phase' = [phase EXCEPT ![a] = "failed"]
    /\ inFlight' = inFlight \ {a}
    /\ UNCHANGED <<kept, written, old, atNode, discarded, isSignedIn, restarts, signOuts>>

NoReply(a) ==
    /\ a \in inFlight
    /\ phase' = [phase EXCEPT ![a] = "retrying"]
    /\ inFlight' = inFlight \ {a}
    /\ atNode' \in {atNode, atNode \cup {a}}
    /\ UNCHANGED <<kept, written, old, discarded, isSignedIn, restarts, signOuts>>

NotSignedIn(a) ==
    /\ ~isSignedIn
    /\ a \in inFlight
    /\ inFlight' = inFlight \ {a}
    /\ UNCHANGED <<kept, written, phase, old, atNode, discarded, isSignedIn, restarts, signOuts>>

Wake(a) ==
    /\ a \in KeptSet
    /\ phase[a] # "failed"
    /\ a \notin inFlight
    /\ phase' = [phase EXCEPT ![a] = "sending"]
    /\ UNCHANGED <<kept, written, old, inFlight, atNode, discarded, isSignedIn, restarts, signOuts>>

Age(a) ==
    /\ a \in written
    /\ a \notin old
    /\ old' = old \cup {a}
    /\ UNCHANGED <<kept, written, phase, inFlight, atNode, discarded, isSignedIn, restarts, signOuts>>

Discard(a) ==
    /\ a \in KeptSet
    /\ phase[a] = "failed"
    /\ kept' = Without(a)
    /\ discarded' = discarded \cup {a}
    /\ UNCHANGED <<written, phase, old, inFlight, atNode, isSignedIn, restarts, signOuts>>

SignOut ==
    /\ isSignedIn
    /\ signOuts < MaxSignOuts
    /\ isSignedIn' = FALSE
    /\ signOuts' = signOuts + 1
    /\ UNCHANGED <<kept, written, phase, old, inFlight, atNode, discarded, restarts>>

SignIn ==
    /\ ~isSignedIn
    /\ isSignedIn' = TRUE
    /\ UNCHANGED <<kept, written, phase, old, inFlight, atNode, discarded, restarts, signOuts>>

(* The app is stopped with posts under way, some of which arrive, and opened again: what waited is tried at once. *)
Restart ==
    /\ restarts < MaxRestarts
    /\ restarts' = restarts + 1
    /\ \E arrived \in SUBSET inFlight : atNode' = atNode \cup arrived
    /\ inFlight' = {}
    /\ phase' = [a \in Answers |-> IF phase[a] = "retrying" THEN "sending" ELSE phase[a]]
    /\ UNCHANGED <<kept, written, old, discarded, isSignedIn, signOuts>>

Answered(a) == Taken(a) \/ Refused(a) \/ NoReply(a) \/ NotSignedIn(a)

Next ==
    \/ \E a \in Answers : Write(a) \/ Try(a) \/ Answered(a) \/ Wake(a) \/ Age(a) \/ Discard(a)
    \/ SignOut \/ SignIn \/ Restart

Fairness ==
    /\ \A a \in Answers : SF_vars(Try(a))
    /\ \A a \in Answers : WF_vars(Answered(a))
    /\ \A a \in Answers : WF_vars(Wake(a))
    /\ \A a \in Answers : WF_vars(Age(a))
    /\ WF_vars(SignIn)

Spec == Init /\ [][Next]_vars /\ Fairness

----------------------------------------------------------------------------
(* The properties. *)

TypeOK ==
    /\ KeptSet \subseteq written
    /\ written \subseteq Answers
    /\ phase \in [Answers -> {"sending", "retrying", "failed"}]
    /\ inFlight \subseteq Answers
    /\ atNode \subseteq written
    /\ discarded \subseteq written

(* Over: taken and known to be taken, or discarded, or stopped. *)
IsOver(a) == a \notin KeptSet \/ phase[a] = "failed"

(* An answer is under way only when every answer written before it on its request is over. *)
Order == \A a \in inFlight : \A b \in Earlier(a) : IsOver(b)

(* No two answers to one request are under way at once: a post under way can still arrive. *)
OneAtATime == \A a, b \in inFlight : RequestOf(a) = RequestOf(b) => a = b

(* The node has an answer only when it has every earlier one of the request, or that one will not be sent again. *)
NodeOrder == \A a \in atNode : \A b \in Earlier(a) : b \in atNode \/ b \in discarded \/ phase[b] = "failed"

(* Where there is room and something that waits for nothing is due, something is tried: held answers take no place. *)
NothingElseWaits ==
    (isSignedIn /\ Room > 0 /\ \E a \in KeptSet : Due(a) /\ ~Held(a)) => \E a \in Answers : ENABLED Try(a)

(* Every kept answer is at some time taken, stopped or discarded. *)
Progress == \A a \in Answers : (a \in KeptSet /\ phase[a] # "failed") ~> IsOver(a)

=============================================================================
