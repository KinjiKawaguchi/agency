---------------------------- MODULE Outbox ----------------------------
\* The order in which a node's outbox sends the answers to one request (crates/agency-core/src/outbox.rs and
\* outbox/order.rs, docs/protocol.md "Decision envelopes").
\*
\* An answer (Answers) is one `answer` or `judge` envelope; RequestOf is the request it answers with the node it goes to
\* (request_of). The variables and the code they stand for:
\*
\*   state[a]    "new" (not kept), "waiting" (in outbox/), "delivered", "refused" (in refused/)
\*   number[a]   Parcel::order, given by `numbered`: one more than the greatest that waits
\*   due[a]      next_at has passed
\*   fails[a]    Parcel::attempts
\*   kept        ghost: the answers in the order the node kept them
\*   arrived     ghost: the answers in the order they reached the team's node
\*
\* Behind is `is_behind_an_answer`. Due answers are tried in any order: the sort of `deliver_in_order` only saves a pass,
\* and the order rests on Behind alone, also when the clock that stamps `queued_at` steps back.
\*
\* Assumed: one process writes the outbox (two that keep at the same moment may give one number), a node that cannot be
\* reached fails at most MaxFails times and then answers, and an answer that stays in the outbox may expire at any time.
EXTENDS Naturals, Sequences

CONSTANTS
    Answers,    \* the envelopes
    Requests,   \* the requests
    MaxFails    \* how often a try may fail to reach the node

VARIABLES RequestOf, state, number, due, fails, kept, arrived

vars == <<RequestOf, state, number, due, fails, kept, arrived>>

Waiting == {a \in Answers : state[a] = "waiting"}

Numbers == {number[a] : a \in Waiting} \cup {0}

Greatest == CHOOSE n \in Numbers : \A m \in Numbers : m <= n

Behind(a) == \E b \in Waiting : RequestOf[b] = RequestOf[a] /\ number[b] < number[a]

Init ==
    /\ RequestOf \in [Answers -> Requests]
    /\ state = [a \in Answers |-> "new"]
    /\ number = [a \in Answers |-> 0]
    /\ due = [a \in Answers |-> FALSE]
    /\ fails = [a \in Answers |-> 0]
    /\ kept = <<>>
    /\ arrived = <<>>

Keep(a) ==
    /\ state[a] = "new"
    /\ state' = [state EXCEPT ![a] = "waiting"]
    /\ number' = [number EXCEPT ![a] = Greatest + 1]
    /\ due' = [due EXCEPT ![a] = TRUE]
    /\ kept' = Append(kept, a)
    /\ UNCHANGED <<RequestOf, fails, arrived>>

Tried(a) == state[a] = "waiting" /\ due[a] /\ ~Behind(a)

Deliver(a) ==
    /\ Tried(a)
    /\ state' = [state EXCEPT ![a] = "delivered"]
    /\ arrived' = Append(arrived, a)
    /\ UNCHANGED <<RequestOf, number, due, fails, kept>>

Refuse(a) ==
    /\ Tried(a)
    /\ state' = [state EXCEPT ![a] = "refused"]
    /\ UNCHANGED <<RequestOf, number, due, fails, kept, arrived>>

Fail(a) ==
    /\ Tried(a)
    /\ fails[a] < MaxFails
    /\ fails' = [fails EXCEPT ![a] = @ + 1]
    /\ due' = [due EXCEPT ![a] = FALSE]
    /\ UNCHANGED <<RequestOf, state, number, kept, arrived>>

BecomeDue(a) ==
    /\ state[a] = "waiting"
    /\ ~due[a]
    /\ due' = [due EXCEPT ![a] = TRUE]
    /\ UNCHANGED <<RequestOf, state, number, fails, kept, arrived>>

Expire(a) ==
    /\ state[a] = "waiting"
    /\ state' = [state EXCEPT ![a] = "refused"]
    /\ UNCHANGED <<RequestOf, number, due, fails, kept, arrived>>

Try(a) == Deliver(a) \/ Refuse(a) \/ Fail(a)

Next == \E a \in Answers : Keep(a) \/ Try(a) \/ BecomeDue(a) \/ Expire(a)

\* Expiry is given no fairness: an answer must end without it.
Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ \A a \in Answers : WF_vars(BecomeDue(a)) /\ WF_vars(Try(a))

TypeOK ==
    /\ state \in [Answers -> {"new", "waiting", "delivered", "refused"}]
    /\ number \in [Answers -> 0..Len(kept)]
    /\ due \in [Answers -> BOOLEAN]
    /\ fails \in [Answers -> 0..MaxFails]

KeptAt(a) == CHOOSE i \in 1..Len(kept) : kept[i] = a

InTheOrderKept ==
    \A i, j \in 1..Len(arrived) :
        (i < j /\ RequestOf[arrived[i]] = RequestOf[arrived[j]]) => KeptAt(arrived[i]) < KeptAt(arrived[j])

EveryAnswerEnds ==
    \A a \in Answers : state[a] = "waiting" ~> state[a] \in {"delivered", "refused"}

=============================================================================
