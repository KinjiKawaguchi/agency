---------------------------- MODULE HandOver ----------------------------
\* The hand-over of one decision from the outbox of the sending node to the team's node, and from there to the team's
\* runtime, while connections are lost and both nodes stop at any step (docs/protocol.md, "Applied at most once, also when
\* a sender goes away or the node stops").
\*
\* The variables and the code they stand for:
\*
\*   kind      "answer" (also a judgement, a priority and a task's change) or "ticket" (createTicket)
\*   isOld     the envelope is past its 7 days (Envelope::is_expired)
\*   the team's node (crates/agency-core/src/decisions.rs, in_hand.rs, crates/agency-adapters/src/files/applied.rs):
\*   isUp      the node runs
\*   mark      TakenEnvelope of the id in applied.json: "none" (not taken), "inHand", "cutShort", "applied"
\*   hand      the hand-over this process has in hand (InHand, recorded_first): "idle", "asked" (the runtime is given the
\*             decision), and how the runtime ended it: "acted", "declined" (400 or 404), "failed" (it cannot act now)
\*   isRepeat  recorded_first's is_repeat: the id was cut short before this hand-over
\*   the sending node (crates/agency-core/src/outbox.rs):
\*   box       the parcel: "waiting", "delivered", "refused", "expired", "notKnown" (the code envelopeCutShort)
\*   isNoted   Parcel::is_handed_over, as it is on disk
\*   wasNoted  is_handed_over of the parcel a try began with
\*   try       "idle", "sent" (on its way to the team's node), "open" (the node hands it over, the connection is open)
\*   ghosts:
\*   effects   how often the runtime carried the decision out, counted to 2
\*   wasCut    a connection was lost after the sending, or a node stopped
\*
\* The actions: Send is `deliver` up to its post (note_handed_over); Arrive is `accept_envelope_for` with refuse_a_copy;
\* Act, Decline and Fail are the runtime's; Settle is the end of recorded_first with the answer to the sender, and
\* SettleUnwritten the same when the file cannot be written; NoConnection and Lose are the PeerErrors that cannot and that
\* may have acted, and Lose is also a stop of the sending node; Start is find_cut_short, and StartUnwritten the same when the file cannot be written; Expire is
\* `expiry`.
\*
\* Assumed: a runtime that says it declined or failed carried nothing out, and one that gives no answer is not modelled
\* (agency#6423); a runtime makes one ticket for an id; the envelope passes every other check each time it arrives; one
\* process of the team's node hands decisions over; writing applied.json is atomic. A team on the sending node itself is
\* not modelled.
EXTENDS Naturals

VARIABLES kind, isOld, isUp, mark, hand, isRepeat, box, isNoted, wasNoted, try, effects, wasCut

teamVars == <<isUp, mark, hand, isRepeat, effects>>
sendVars == <<box, isNoted, wasNoted, try>>
vars == <<kind, isOld, teamVars, sendVars, wasCut>>

Init ==
    /\ kind \in {"answer", "ticket"}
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

Begin ==
    /\ hand' = "asked"
    /\ isRepeat' = (mark = "cutShort")
    /\ mark' = "inHand"
    /\ try' = "open"
    /\ UNCHANGED <<isUp, effects, box, isNoted, wasNoted>>

Told(how) == Ends(how) /\ UNCHANGED teamVars

ComeAgain == TriesAgain /\ UNCHANGED teamVars

Arrive ==
    /\ try = "sent" /\ isUp
    /\ CASE isOld -> Told(IF wasNoted THEN "notKnown" ELSE "refused")
         [] ~isOld /\ hand # "idle" -> ComeAgain
         [] ~isOld /\ hand = "idle" /\ mark = "inHand" -> ComeAgain
         [] ~isOld /\ hand = "idle" /\ mark = "applied" -> Told("delivered")
         [] ~isOld /\ hand = "idle" /\ mark = "cutShort" /\ kind = "answer" -> Told("notKnown")
         [] OTHER -> Begin
    /\ UNCHANGED <<kind, isOld, wasCut>>

Act ==
    /\ hand = "asked"
    /\ hand' = "acted"
    /\ effects' = IF kind = "ticket" \/ effects = 0 THEN 1 ELSE 2
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, sendVars, wasCut>>

Decline ==
    /\ hand = "asked"
    /\ hand' = "declined"
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, effects, sendVars, wasCut>>

Fail ==
    /\ hand = "asked"
    /\ hand' = "failed"
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, effects, sendVars, wasCut>>

\* What the sender is told when its connection is still open.
Answer ==
    CASE try # "open" -> UNCHANGED sendVars
      [] try = "open" /\ hand = "acted" -> Ends("delivered")
      [] try = "open" /\ hand = "declined" -> Ends(IF isRepeat THEN "notKnown" ELSE "refused")
      [] try = "open" /\ hand = "failed" -> TriesAgain

LetGo == IF isRepeat THEN "cutShort" ELSE "none"

Settle ==
    /\ hand \in {"acted", "declined", "failed"}
    /\ mark' = IF hand = "acted" THEN "applied" ELSE LetGo
    /\ hand' = "idle"
    /\ Answer
    /\ UNCHANGED <<kind, isOld, isUp, isRepeat, effects, wasCut>>

SettleUnwritten ==
    /\ hand \in {"acted", "declined", "failed"}
    /\ hand' = "idle"
    /\ Answer
    /\ UNCHANGED <<kind, isOld, isUp, mark, isRepeat, effects, wasCut>>

\* The open connection ends with the node.
Stop ==
    /\ isUp
    /\ isUp' = FALSE
    /\ hand' = "idle"
    /\ isRepeat' = FALSE
    /\ try' = IF try = "open" THEN "idle" ELSE try
    /\ wasCut' = TRUE
    /\ UNCHANGED <<kind, isOld, mark, effects, box, isNoted, wasNoted>>

Start ==
    /\ ~isUp
    /\ isUp' = TRUE
    /\ mark' = IF mark = "inHand" THEN "cutShort" ELSE mark
    /\ UNCHANGED <<kind, isOld, hand, isRepeat, effects, sendVars, wasCut>>

StartUnwritten ==
    /\ ~isUp
    /\ isUp' = TRUE
    /\ UNCHANGED <<kind, isOld, mark, hand, isRepeat, effects, sendVars, wasCut>>

Next ==
    \/ GrowOld \/ Send \/ Expire \/ NoConnection \/ Lose
    \/ Arrive \/ Act \/ Decline \/ Fail \/ Settle \/ SettleUnwritten
    \/ Stop \/ Start \/ StartUnwritten

\* Time passes, a try that gets no answer is given up, and the outbox sweeps what is old. Nothing is asked of the team's
\* node or of its runtime: a decision ends also when they never come back.
Spec == Init /\ [][Next]_vars /\ WF_vars(GrowOld) /\ WF_vars(Lose) /\ WF_vars(Expire)

TypeOK ==
    /\ kind \in {"answer", "ticket"}
    /\ {isOld, isUp, isRepeat, isNoted, wasNoted, wasCut} \subseteq BOOLEAN
    /\ mark \in {"none", "inHand", "cutShort", "applied"}
    /\ hand \in {"idle", "asked", "acted", "declined", "failed"}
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
