---------------------------- MODULE HandOver ----------------------------
\* The hand-over of one decision from the outbox of the sending node to the team's node, and from there to the team's
\* runtime, while connections are lost and both nodes stop at any step (docs/protocol.md, "Applied at most once, also when
\* a sender goes away or the node stops").
\*
\* The variables and the code they stand for:
\*
\*   kind      "answer", "judge", "priority" (prioritize: a value the runtime sets each time it is called), or "once":
\*             createTicket, setStatus and assign, which the runtime does once for an id however often it is called, or
\*             "byId": an answer, a judgement or a priority toward a runtime that lists `decisionId`, every call with the id
\*   isOld     the envelope is past its 7 days (Envelope::is_expired)
\*   the team's node (crates/agency-core/src/decisions.rs, decisions/answering.rs, in_hand.rs,
\*   crates/agency-adapters/src/files/applied.rs):
\*   isUp      the node runs
\*   mark      TakenEnvelope of the id in applied.json: "none" (not taken), "inHand", "unanswered", "cutShort", "applied"
\*   hand      the hand-over this process has in hand (InHand, recorded_first): "idle", "asked" (the runtime is given the
\*             decision), and how the call ended: "acted", "declined" (400 or 404), "failed" (it cannot act now), "silent"
\*             (no answer says how it ended: RuntimeError::may_have_acted); for "byId" also "checking": the runtime has no
\*             record of the decision, and the node checks the request again before it calls
\*   isRepeat  recorded_first's is_repeat: an earlier hand-over may have acted
\*   the team's runtime that lists `decisionId`:
\*   record    what `decisionOutcome` answers: "none", "begun", or how the decision ended: "did", "declined"
\*   the team's runtime that does not, which takes no id with an answer or a judgement:
\*   isLate    a call that the node stopped waiting for may still be carried out
\*   isLast    the words are the last ones of the request's thread, or the priority is the one decided: the same again
\*             changes nothing
\*   isOverlap an answer was handed over again while an earlier call was still to land
\*   the sending node (crates/agency-core/src/outbox.rs):
\*   box       the parcel: "waiting", "delivered", "refused", "expired", "notKnown" (the code envelopeCutShort)
\*   isNoted   Parcel::is_handed_over, as it is on disk
\*   wasNoted  is_handed_over of the parcel a try began with
\*   try       "idle", "sent" (on its way to the team's node), "open" (the node hands it over, the connection is open)
\*   ghosts:
\*   effects   how often the runtime carried the decision out, counted to 2: a priority set again counts only when somebody
\*             set another one in between
\*   wasCut    a connection was lost after the sending, a node stopped, or the runtime gave no answer
\*
\* The actions: Send is `deliver` up to its post (note_handed_over); Arrive is `accept_envelope_for` with refuse_a_copy and
\* the look of answering::apply; Act, Decline, Fail, Silent and Land are the runtime's, and Write is somebody who writes in
\* the thread or sets another priority; Settle is the end of recorded_first and answering::after_a_failure with the answer to the sender, and its
\* file may not be written; NoConnection and Lose are the PeerErrors that cannot and that may have acted, and Lose is also a
\* stop of the sending node; Start is find_cut_short, whose file may not be written; Expire is `expiry`.
\*
\* Assumed of the runtime: one that says it declined or failed carried nothing out in that call; the very same answer again,
\* with nothing after it, writes nothing; a judgement on a block that is gone is declined; a ticket and a task's change are
\* done once; its view shows the words of an answer from the moment they stand there, and a judgement that
\* cleared its block it does not show. What a runtime without ids cannot give is assumed in Write: nobody writes in the
\* thread between an answer and an earlier call of it that lands after the node looked, and nobody sets another priority
\* between a call without an answer, or one that is still to land, and the next one (agency#6423).
\* Assumed of a runtime that lists `decisionId` (docs/protocol.md): it begins a record before it writes, and keeps it for as
\* long as a copy can come; what the decision writes carries the id, so that a call that finds a record begun knows whether
\* it was written; it records a refusal only when nothing was written; it lists the feature for as long as the decision
\* lives. One call without the id, or a runtime that is found not to list the feature any more, makes the decision one of the
\* other kinds to its end, which the node writes down with its mark. Nothing is assumed of who writes in between, and that
\* a priority whose first call never landed is set late, over one somebody set since, is not counted.
\* Assumed of the nodes: one process of the team's node hands decisions over; writing applied.json is atomic; the envelope
\* passes the checks made before its id is read (the member, the device, the place of the team) each time it arrives. A team
\* on the sending node itself is not modelled.
EXTENDS Naturals

VARIABLES kind, isOld, isUp, mark, hand, isRepeat, box, isNoted, wasNoted, try, effects, isLate, isLast, isOverlap, record,
    wasCut

runVars == <<effects, isLate, isLast, isOverlap, record>>
teamVars == <<isUp, mark, hand, isRepeat, runVars>>
sendVars == <<box, isNoted, wasNoted, try>>
vars == <<kind, isOld, teamVars, sendVars, wasCut>>

Init ==
    /\ kind \in {"answer", "judge", "priority", "once", "byId"}
    /\ isOld = FALSE
    /\ isUp = TRUE
    /\ mark = "none"
    /\ hand = "idle"
    /\ isRepeat = FALSE
    /\ box = "waiting"
    /\ isNoted = FALSE
    /\ wasNoted = FALSE
    /\ try = "idle"
    /\ effects = 0
    /\ isLate = FALSE
    /\ isLast = FALSE
    /\ isOverlap = FALSE
    /\ record = "none"
    /\ wasCut = FALSE

GrowOld ==
    /\ ~isOld
    /\ isOld' = TRUE
    /\ UNCHANGED <<kind, teamVars, sendVars, wasCut>>

\* The sending node. A parcel that is old is swept before any try, and never sent.

Send ==
    /\ box = "waiting" /\ try = "idle" /\ ~isOld
    /\ wasNoted' = isNoted
    /\ isNoted' = TRUE
    /\ try' = "sent"
    /\ UNCHANGED <<kind, isOld, teamVars, box, wasCut>>

Expire ==
    /\ box = "waiting" /\ try = "idle" /\ isOld
    /\ box' = IF isNoted THEN "notKnown" ELSE "expired"
    /\ UNCHANGED <<kind, isOld, teamVars, isNoted, wasNoted, try, wasCut>>

\* The try ends the parcel.
Ends(how) ==
    /\ box' = how
    /\ try' = "idle"
    /\ UNCHANGED <<isNoted, wasNoted>>

\* The try failed and cannot have acted: the note is again what it was before.
TriesAgain ==
    /\ isNoted' = wasNoted
    /\ try' = "idle"
    /\ UNCHANGED <<box, wasNoted>>

NoConnection ==
    /\ try = "sent"
    /\ TriesAgain
    /\ UNCHANGED <<kind, isOld, teamVars, wasCut>>

\* No answer came back, or the sending node stopped in the try: the note stays as it is on disk, and a hand-over that
\* began goes on.
Lose ==
    /\ try # "idle"
    /\ try' = "idle"
    /\ wasCut' = TRUE
    /\ UNCHANGED <<kind, isOld, teamVars, box, isNoted, wasNoted>>

\* The team's node.

\* The mark a write leaves, when the file can be written.
Written(new) == mark' \in {new, mark}

Begin ==
    /\ hand' = "asked"
    /\ isRepeat' = (mark \in {"cutShort", "unanswered"})
    /\ mark' = "inHand"
    /\ try' = "open"
    /\ isOverlap' = (isOverlap \/ isLate)
    /\ UNCHANGED <<isUp, effects, isLate, isLast, record, box, isNoted, wasNoted>>

Told(how) == Ends(how) /\ UNCHANGED teamVars

ComeAgain == TriesAgain /\ UNCHANGED teamVars

ToldAnd(how, new) ==
    /\ Ends(how)
    /\ Written(new)
    /\ UNCHANGED <<isUp, hand, isRepeat, runVars>>

\* What a look finds in a view that is shown.
IsThere == kind = "answer" /\ effects > 0

\* An answer or a judgement of which an earlier hand-over may have acted.
LookedFor ==
    \/ ComeAgain
    \/ IsThere /\ ToldAnd("delivered", "applied")
    \/ ~IsThere /\ mark = "cutShort" /\ Told("notKnown")
    \/ ~IsThere /\ mark = "unanswered" /\ (Begin \/ ToldAnd("notKnown", "cutShort"))

\* A decision with an id of which an earlier hand-over may have acted: the runtime is asked how it ended, and may not answer.
ByOutcome ==
    \/ ComeAgain
    \/ record = "did" /\ ToldAnd("delivered", "applied")
    \/ record = "declined" /\ ToldAnd("refused", "none")
    \/ /\ record = "none"
       /\ hand' = "checking"
       /\ isRepeat' = TRUE
       /\ try' = "open"
       /\ UNCHANGED <<isUp, mark, runVars, box, isNoted, wasNoted>>

Arrive ==
    /\ try = "sent" /\ isUp
    /\ CASE isOld -> Told(IF wasNoted THEN "notKnown" ELSE "refused")
         [] ~isOld /\ hand # "idle" -> ComeAgain
         [] ~isOld /\ hand = "idle" /\ mark = "inHand" -> ComeAgain
         [] ~isOld /\ hand = "idle" /\ mark = "applied" -> Told("delivered")
         [] ~isOld /\ hand = "idle" /\ mark = "cutShort" /\ kind = "priority" -> Told("notKnown")
         [] ~isOld /\ hand = "idle" /\ mark \in {"cutShort", "unanswered"} /\ kind \in {"answer", "judge"} -> LookedFor
         [] ~isOld /\ hand = "idle" /\ mark \in {"cutShort", "unanswered"} /\ kind = "byId" -> ByOutcome
         [] ~isOld /\ hand = "idle" /\ mark = "none" /\ kind = "byId" -> Begin \/ Told("refused")
         [] OTHER -> Begin
    /\ UNCHANGED <<kind, isOld, wasCut>>

\* The team's runtime.

CarriedOut ==
    /\ effects' = IF kind \in {"judge", "once"} THEN 1 ELSE IF isLast THEN effects ELSE IF effects = 0 THEN 1 ELSE 2
    /\ isLast' = TRUE

IsBlockGone == kind = "judge" /\ effects > 0

Act ==
    /\ hand = "asked" /\ ~IsBlockGone /\ kind # "byId"
    /\ hand' = "acted"
    /\ CarriedOut
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, isLate, isOverlap, record, sendVars, wasCut>>

Ended(how) ==
    /\ hand = "asked"
    /\ hand' = how
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, sendVars>>

Decline == kind # "byId" /\ Ended("declined") /\ UNCHANGED <<runVars, wasCut>>

Fail == kind # "byId" /\ Ended("failed") /\ UNCHANGED <<runVars, wasCut>>

\* It was carried out, or it may be later.
Silent ==
    /\ Ended("silent")
    /\ \/ kind # "byId" /\ CarriedOut /\ isLate' = isLate
       \/ isLate' = TRUE /\ UNCHANGED <<effects, isLast>>
    /\ wasCut' = TRUE
    /\ UNCHANGED <<isOverlap, record>>

\* One of the calls that are late is carried out; after more than one, another may still be late.
Land ==
    /\ isLate /\ kind # "byId"
    /\ CarriedOut
    /\ isLate' \in {FALSE, isOverlap}
    /\ UNCHANGED <<kind, isOld, isUp, mark, hand, isRepeat, isOverlap, record, sendVars, wasCut>>

\* No call of a priority is to come any more.
IsPrioritySettled == mark \in {"cutShort", "applied"} /\ ~isLate

Write ==
    /\ isLast /\ ~isOverlap
    /\ kind = "priority" => IsPrioritySettled
    /\ isLast' = FALSE
    /\ UNCHANGED <<kind, isOld, isUp, mark, hand, isRepeat, effects, isLate, isOverlap, record, sendVars, wasCut>>

\* The team's runtime that lists `decisionId`. A call, also one the node waits for no more, goes on from the record as it
\* finds it, and may end between any two steps.

Goes(next) ==
    /\ kind = "byId" /\ (hand = "asked" \/ isLate)
    /\ next
    /\ UNCHANGED <<kind, isOld, isUp, mark, hand, isRepeat, isLate, isLast, isOverlap, sendVars, wasCut>>

Work ==
    \/ Goes(record = "none" /\ record' = "begun" /\ UNCHANGED effects)
    \/ Goes(record = "begun" /\ effects = 0 /\ effects' = 1 /\ UNCHANGED record)
    \/ Goes(record = "begun" /\ effects > 0 /\ record' = "did" /\ UNCHANGED effects)
    \/ Goes(record = "begun" /\ effects = 0 /\ record' = "declined" /\ UNCHANGED effects)

LateEnds ==
    /\ kind = "byId" /\ isLate
    /\ isLate' = FALSE
    /\ UNCHANGED <<kind, isOld, isUp, mark, hand, isRepeat, effects, isLast, isOverlap, record, sendVars, wasCut>>

\* It answers what is recorded, or 503, which says nothing of what was begun.
Recorded == kind = "byId" /\ record = "did" /\ Ended("acted") /\ UNCHANGED <<runVars, wasCut>>

Refused == kind = "byId" /\ record = "declined" /\ Ended("declined") /\ UNCHANGED <<runVars, wasCut>>

Cannot == kind = "byId" /\ Ended("failed") /\ wasCut' = TRUE /\ UNCHANGED runVars

\* What the sender is told when its connection is still open. A try that may have acted leaves the note.
Answer(how) ==
    CASE try # "open" -> UNCHANGED sendVars
      [] try = "open" /\ how = "again" -> TriesAgain
      [] try = "open" /\ how = "silent" -> try' = "idle" /\ UNCHANGED <<box, isNoted, wasNoted>>
      [] OTHER -> Ends(how)

SettledAs(new, how) == Written(new) /\ Answer(how)

\* A look after the call may find what it did, or an earlier one; or it finds nothing, or the view is not shown.
Settle ==
    /\ hand \notin {"idle", "checking", "asked"}
    /\ hand' = "idle"
    /\ \/ hand = "acted" /\ SettledAs("applied", "delivered")
       \/ hand = "silent" /\ SettledAs("unanswered", "silent")
       \/ hand = "failed" /\ kind = "byId" /\ SettledAs("unanswered", "silent")
       \/ hand = "failed" /\ kind # "byId" /\ SettledAs(IF isRepeat THEN "unanswered" ELSE "none", "again")
       \/ hand = "declined" /\ (~isRepeat \/ kind = "byId") /\ SettledAs("none", "refused")
       \/ hand = "declined" /\ isRepeat /\ kind # "byId" /\ SettledAs("cutShort", "notKnown")
       \/ (hand = "silent" \/ isRepeat) /\ IsThere /\ SettledAs("applied", "delivered")
    /\ UNCHANGED <<kind, isOld, isUp, isRepeat, runVars, wasCut>>

\* The request still waits for its person: the decision is handed over again.
Passes ==
    /\ hand = "checking"
    /\ hand' = "asked"
    /\ mark' = "inHand"
    /\ UNCHANGED <<kind, isOld, isUp, isRepeat, runVars, sendVars, wasCut>>

\* It does not: an earlier call may have been carried out since the runtime was asked, so it is asked once more.
FailsTheCheck ==
    /\ hand = "checking"
    /\ hand' = "idle"
    /\ \/ UNCHANGED mark /\ Answer("again")
       \/ record = "did" /\ SettledAs("applied", "delivered")
       \/ record = "declined" /\ SettledAs("none", "refused")
       \/ record = "none" /\ SettledAs("cutShort", "notKnown")
    /\ UNCHANGED <<kind, isOld, isUp, isRepeat, runVars, wasCut>>

\* The open connection ends with the node. A call of the runtime may go on without it.
Stop ==
    /\ isUp
    /\ isUp' = FALSE
    /\ hand' = "idle"
    /\ isRepeat' = FALSE
    /\ isLate' = (isLate \/ hand = "asked")
    /\ try' = IF try = "open" THEN "idle" ELSE try
    /\ wasCut' = TRUE
    /\ UNCHANGED <<kind, isOld, mark, effects, isLast, isOverlap, record, box, isNoted, wasNoted>>

Start ==
    /\ ~isUp
    /\ isUp' = TRUE
    /\ Written(IF mark = "inHand" THEN "cutShort" ELSE mark)
    /\ UNCHANGED <<kind, isOld, hand, isRepeat, runVars, sendVars, wasCut>>

Next ==
    \/ GrowOld \/ Send \/ Expire \/ NoConnection \/ Lose
    \/ Arrive \/ Settle \/ Stop \/ Start
    \/ Act \/ Decline \/ Fail \/ Silent \/ Land \/ Write
    \/ Passes \/ FailsTheCheck \/ Work \/ LateEnds \/ Recorded \/ Refused \/ Cannot

\* Time passes, a try that gets no answer is given up, and the outbox sweeps what is old. Nothing is asked of the team's
\* node or of its runtime: a decision ends also when they never come back.
Spec == Init /\ [][Next]_vars /\ WF_vars(GrowOld) /\ WF_vars(Lose) /\ WF_vars(Expire)

TypeOK ==
    /\ kind \in {"answer", "judge", "priority", "once", "byId"}
    /\ record \in {"none", "begun", "did", "declined"}
    /\ {isOld, isUp, isRepeat, isLate, isLast, isOverlap, isNoted, wasNoted, wasCut} \subseteq BOOLEAN
    /\ mark \in {"none", "inHand", "unanswered", "cutShort", "applied"}
    /\ hand \in {"idle", "checking", "asked", "acted", "declined", "failed", "silent"}
    /\ box \in {"waiting", "delivered", "refused", "expired", "notKnown"}
    /\ try \in {"idle", "sent", "open"}
    /\ effects \in 0..2

\* The runtime carries a decision out at most once, whatever stops and however often it is sent.
CarriedOutOnce == effects <= 1

\* What is told as delivered was carried out.
DeliveredIsTrue == box = "delivered" => effects > 0

\* What is told as refused or expired was not carried out, and is not later.
RefusedIsTrue == box \in {"refused", "expired"} => effects = 0

\* That nobody can know it is said only when something was cut.
NotKnownHasACause == box = "notKnown" => wasCut

\* Every decision ends, so its person is told.
EveryDecisionEnds == box = "waiting" ~> box # "waiting"

=============================================================================
