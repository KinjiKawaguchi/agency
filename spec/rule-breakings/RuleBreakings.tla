---------------------------- MODULE RuleBreakings ----------------------------
(* The broken rules of a node's plugins and what they do besides marking ("When a rule breaks" of "Plugins" in      *)
(* docs/protocol.md; agency#3449): however the reads of several rules, the node's passes, the team's runtime, a     *)
(* crash and the clock interleave, each breaking takes `notify` and `request` at most once, each at most once in    *)
(* PerRule for a rule, the node's requests and notices stay within their bounds, one attempt is filed at most once, *)
(* no request goes to a team that moved, and an answer the node holds is always of a claim it can settle. Each      *)
(* action names the code it stands for, in crates/agency-core/src/plugins/breakings/:                               *)
(*   Read      steps.rs  RuleBreakings::observed: broken starts a breaking, ok ends it (`ended`) and marks its      *)
(*                       request `toClose`; a claimed request stays to be settled (`isEnded`); unknown changes      *)
(*                       nothing                                                                                    *)
(*   Detach    steps.rs  RuleBreakings::followed with no attachment: the breaking ends                              *)
(*   Unname    steps.rs  RuleBreakings::followed with the attachment kept and `a` no longer named while the         *)
(*                       other action has a step: `a`'s step goes, but a claimed request, which stays until it is   *)
(*                       settled; a request the node filed and that waits is to be closed                           *)
(*   Claim     due.rs    `due` (the rule's last time, and `Room`) and steps.rs `claimed`, under the record's lock:  *)
(*                       the attempt is written, and counts at once                                                 *)
(*   Again     due.rs    `due` of a claim whose call failed, once `retryAt` is past (`isRetry`)                     *)
(*   Ask       the runtime's `ask`, made without the lock: it files the request, answers that nothing was filed     *)
(*             (503, 429), refuses, or does not answer (filed or not); with a `writeId` it files one attempt once   *)
(*             and answers a second `ask` of it with the first answer                                               *)
(*   Settle    steps.rs  `settled`, under the lock again: `Filed` (the request is the node's, to close when its     *)
(*             breaking ended meanwhile), `Retry` (nothing filed, or no answer with a `writeId`: the claim waits    *)
(*             RetryAfter) or `Ended` (refused, or no answer without a `writeId`: lost, never asked again)          *)
(*   Moved     steps.rs  `settled` with `Outcome::Ended`: the team of a claimed request moved to another node       *)
(*   Told      steps.rs  `settled` with `Outcome::Told`: the push check recorded the notice's key                   *)
(*   Restart   the node stops between any two steps: what it knows is the record, and a claimed request with no     *)
(*             id is asked again with its `writeId`, or, to a runtime without them, counts as taken (lost)          *)
(*   Answered  the owner answers the node's request: `without_request`                                              *)
(*   Close     the node closes a request whose breaking ended (`toClose`): `without_request`, or `close_failed`,    *)
(*             which lets it go after CloseTries                                                                    *)
(*   TeamClose the runtime closes the node's request on its own: it no longer waits (`without_request`)             *)
(*   Move      the definition moves team T1 to another node                                                         *)
(*   Tick      the node's clock moves on                                                                            *)
(* Each step under the lock is one action; the runtime's `ask` is one of its own, between Claim and Settle.         *)
(*                                                                                                                  *)
(* Proved, for every interleaving within the bounds of the configurations: the invariants below. RuleBreakings.cfg  *)
(* checks two rules of one team with bounds of one, and an attachment of one of them that stops naming one action   *)
(* (`Unname`, for the rules in UnnameRules); RuleBreakingsNode.cfg two rules of two teams, for the node's bound,    *)
(* without `Unname`: an action no longer named changes no request's count, and each configuration stays within the  *)
(* time of its job. `Unname` of either action for every rule was checked once to the end on both configurations,    *)
(* with MaxTime = 3 and no error (RuleBreakings 49,210,624 distinct states in 26 min, RuleBreakingsNode 54,917,818  *)
(* in 28 min). The clock runs to MaxTime = 2 with PerRule = 2 and RetryAfter = 1: within one behaviour a call       *)
(* claimed at 0 that fails is made again at 1, and the rule's bound has passed for a claim at 2. A third tick       *)
(* multiplied the states by about five (RuleBreakings 20,543,026 distinct states, RuleBreakingsNode 16,012,844) and *)
(* took no action and no part of one that two ticks do not (TLC's -coverage of both configurations, agency#3714).   *)
(*                                                                                                                  *)
(* Assumed: each step under the lock is atomic (the store's lock and its write of the whole record); the clock does *)
(* not go back; a runtime that takes a `writeId` files one attempt once and answers a second `ask` of it with the   *)
(* first answer; a request's id names one request of one team. Not modelled: the notify's push itself (Told only    *)
(* settles), and the 3 reads a failed close waits (a close is tried at any step).                                   *)
EXTENDS Integers, FiniteSets

CONSTANTS Rules, T1Rules, PerRule, RetryAfter, PerTeam, PerNode, Notices, CloseTries, MaxTime, UnnameRules

NoTime == -100
Times == {NoTime} \cup (0..MaxTime + RetryAfter)
Actions == {"notify", "request"}
(* Each rule's unit is a team: T1 holds T1Rules, and T2 the others. *)
Team(r) == IF r \in T1Rules THEN "T1" ELSE "T2"
Teams == {Team(r) : r \in Rules}

VARIABLES now, open, isEnded, step, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings,
          held, moved, claims, gapKept, askedMoved

vars == <<now, open, isEnded, step, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings,
          held, moved, claims, gapKept, askedMoved>>

(* answer[r]: the answer of the runtime the node holds in memory and has not written yet ("none" when no call is  *)
(* in flight); took[r]: the runtime filed the claimed attempt; filings[r]: how many times it filed it; held[r]: the *)
(* requests of the rule the runtime holds and that wait. claims, gapKept and askedMoved are the     *)
(* model's own record, not the node's.                                                                              *)
TypeOK ==
    /\ now \in 0..MaxTime
    /\ open \in [Rules -> BOOLEAN]
    /\ isEnded \in [Rules -> BOOLEAN]
    /\ step \in [Rules -> [Actions -> {"none", "waiting", "claimed", "done"}]]
    /\ retryAt \in [Rules -> Times]
    /\ writeId \in [Rules -> BOOLEAN]
    /\ last \in [Rules -> [Actions -> Times]]
    /\ notices \subseteq (Rules \X (0..MaxTime))
    /\ filed \in [Rules -> {"none", "waiting", "toClose"}]
    /\ closeFailures \in [Rules -> 0..CloseTries]
    /\ answer \in [Rules -> {"none", "filed", "busy", "refused", "silent"}]
    /\ took \in [Rules -> BOOLEAN]
    /\ filings \in [Rules -> 0..3]
    /\ held \in [Rules -> 0..4]
    /\ moved \in BOOLEAN
    /\ claims \in [Rules -> [Actions -> 0..3]]
    /\ gapKept \in BOOLEAN
    /\ askedMoved \in BOOLEAN

Init ==
    /\ now = 0
    /\ open = [r \in Rules |-> FALSE]
    /\ isEnded = [r \in Rules |-> FALSE]
    /\ step = [r \in Rules |-> [a \in Actions |-> "none"]]
    /\ retryAt = [r \in Rules |-> NoTime]
    /\ writeId = [r \in Rules |-> FALSE]
    /\ last = [r \in Rules |-> [a \in Actions |-> NoTime]]
    /\ notices = {}
    /\ filed = [r \in Rules |-> "none"]
    /\ closeFailures = [r \in Rules |-> 0]
    /\ answer = [r \in Rules |-> "none"]
    /\ took = [r \in Rules |-> FALSE]
    /\ filings = [r \in Rules |-> 0]
    /\ held = [r \in Rules |-> 0]
    /\ moved = FALSE
    /\ claims = [r \in Rules |-> [a \in Actions |-> 0]]
    /\ gapKept = TRUE
    /\ askedMoved = FALSE

IsMoved(r) == moved /\ Team(r) = "T1"

(* The node's requests that wait, or are claimed and not settled, by rule. *)
Pending(r) == filed[r] # "none" \/ step[r]["request"] = "claimed"

(* `Room`: a request when none of the rule's waits and the team and the node have room; a notice when the notices *)
(* of the last PerRule leave room.                                                                                 *)
HasRoom(r, a) ==
    IF a = "notify"
    THEN Cardinality({n \in notices : n[2] + PerRule > now}) < Notices
    ELSE /\ filed[r] = "none"
         /\ Cardinality({o \in Rules : Team(o) = Team(r) /\ Pending(o)}) < PerTeam
         /\ Cardinality({o \in Rules : Pending(o)}) < PerNode

IsPastRuleBound(r, a) == last[r][a] = NoTime \/ last[r][a] + PerRule <= now

Keep(names) == UNCHANGED names

(* `ended`: the breaking goes, unless its request is claimed: then it stays, ended, until the claim is settled. *)
End(r) ==
    /\ open[r]
    /\ open' = [open EXCEPT ![r] = FALSE]
    /\ isEnded' = [isEnded EXCEPT ![r] = (step[r]["request"] = "claimed")]
    /\ step' = [step EXCEPT ![r] = [a \in Actions |->
                    IF a = "request" /\ step[r][a] = "claimed" THEN "claimed" ELSE "none"]]
    /\ filed' = [filed EXCEPT ![r] = IF filed[r] = "waiting" THEN "toClose" ELSE filed[r]]
    /\ Keep(<<now, retryAt, writeId, last, notices, closeFailures, answer, took, filings, held, moved, claims,
              gapKept, askedMoved>>)

Start(r) ==
    /\ ~open[r] /\ ~isEnded[r]
    /\ open' = [open EXCEPT ![r] = TRUE]
    /\ step' = [step EXCEPT ![r] = [a \in Actions |-> "waiting"]]
    /\ claims' = [claims EXCEPT ![r] = [a \in Actions |-> 0]]
    /\ Keep(<<now, isEnded, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings, held,
              moved, gapKept, askedMoved>>)

Read(r) == Start(r) \/ End(r)

Detach(r) == End(r)

(* `followed` with the attachment kept, `a` no longer named while the other action still has a step (with none,   *)
(* the breaking ends: Detach). It is taken again at each later read, as `followed` is, so a request filed meanwhile *)
(* is closed. A step that is gone never comes back in this breaking: Claim takes only a waiting one.                *)
Unname(r, a) ==
    /\ r \in UnnameRules /\ open[r]
    /\ \E o \in Actions \ {a}: step[r][o] # "none"
    /\ step' = [step EXCEPT ![r][a] = IF a = "request" /\ step[r][a] = "claimed" THEN "claimed" ELSE "none"]
    /\ filed' = [filed EXCEPT ![r] = IF a = "request" /\ filed[r] = "waiting" THEN "toClose" ELSE filed[r]]
    /\ Keep(<<now, open, isEnded, retryAt, writeId, last, notices, closeFailures, answer, took, filings, held, moved,
              claims, gapKept, askedMoved>>)

Claim(r, a) ==
    /\ open[r] /\ step[r][a] = "waiting"
    /\ IsPastRuleBound(r, a)
    /\ HasRoom(r, a)
    /\ step' = [step EXCEPT ![r][a] = "claimed"]
    /\ last' = [last EXCEPT ![r][a] = now]
    /\ notices' = IF a = "notify" THEN notices \cup {<<r, now>>} ELSE notices
    /\ claims' = [claims EXCEPT ![r][a] = @ + 1]
    \* Written from what the bound says, not through IsPastRuleBound, which guards this step: a change there is then
    \* seen by OncePerRuleBound instead of being taken for the bound.
    /\ gapKept' = (gapKept /\ (last[r][a] = NoTime \/ now - last[r][a] >= PerRule))
    /\ \E w \in BOOLEAN: writeId' = [writeId EXCEPT ![r] = IF a = "request" THEN w ELSE writeId[r]]
    /\ took' = [took EXCEPT ![r] = IF a = "request" THEN FALSE ELSE took[r]]
    /\ filings' = [filings EXCEPT ![r] = IF a = "request" THEN 0 ELSE filings[r]]
    /\ retryAt' = [retryAt EXCEPT ![r] = IF a = "request" THEN NoTime ELSE retryAt[r]]
    /\ Keep(<<now, open, isEnded, filed, closeFailures, answer, held, moved, askedMoved>>)

Again(r) ==
    /\ step[r]["request"] = "claimed" /\ answer[r] = "none"
    /\ retryAt[r] # NoTime /\ retryAt[r] <= now
    /\ retryAt' = [retryAt EXCEPT ![r] = NoTime]
    /\ Keep(<<now, open, isEnded, step, writeId, last, notices, filed, closeFailures, answer, took, filings, held,
              moved, claims, gapKept, askedMoved>>)

(* The runtime files the attempt (once more, unless it answers this `writeId` once). *)
Files(r) ==
    /\ took' = [took EXCEPT ![r] = TRUE]
    /\ filings' = [filings EXCEPT ![r] = @ + 1]
    /\ held' = [held EXCEPT ![r] = @ + 1]

Ask(r) ==
    /\ step[r]["request"] = "claimed" /\ retryAt[r] = NoTime /\ answer[r] = "none"
    /\ ~IsMoved(r)
    /\ askedMoved' = (askedMoved \/ IsMoved(r))
    /\ IF writeId[r] /\ took[r]
       THEN /\ answer' = [answer EXCEPT ![r] = "filed"]
            /\ Keep(<<took, filings, held>>)
       ELSE \/ /\ answer' = [answer EXCEPT ![r] = "filed"] /\ Files(r)
            \/ /\ answer' = [answer EXCEPT ![r] = "silent"] /\ Files(r)
            \/ /\ \E out \in {"busy", "refused", "silent"}: answer' = [answer EXCEPT ![r] = out]
               /\ Keep(<<took, filings, held>>)
    /\ Keep(<<now, open, isEnded, step, retryAt, writeId, last, notices, filed, closeFailures, moved, claims,
              gapKept>>)

(* A claim that is settled for good: done, and a breaking that ended meanwhile goes. *)
Done(r) ==
    /\ step' = [step EXCEPT ![r]["request"] = IF isEnded[r] THEN "none" ELSE "done"]
    /\ isEnded' = [isEnded EXCEPT ![r] = FALSE]

Settle(r) ==
    /\ step[r]["request"] = "claimed" /\ answer[r] # "none"
    /\ answer' = [answer EXCEPT ![r] = "none"]
    /\ CASE answer[r] = "filed" ->
              /\ Done(r)
              /\ filed' = [filed EXCEPT ![r] = IF isEnded[r] THEN "toClose" ELSE "waiting"]
              /\ Keep(<<retryAt>>)
         [] answer[r] = "busy" \/ (answer[r] = "silent" /\ writeId[r]) ->
              /\ retryAt' = [retryAt EXCEPT ![r] = now + RetryAfter]
              /\ Keep(<<step, isEnded, filed>>)
         [] OTHER ->
              /\ Done(r)
              /\ Keep(<<retryAt, filed>>)
    /\ Keep(<<now, open, writeId, last, notices, closeFailures, took, filings, held, moved, claims, gapKept,
              askedMoved>>)

Moved(r) ==
    /\ step[r]["request"] = "claimed" /\ answer[r] = "none" /\ IsMoved(r)
    /\ Done(r)
    /\ Keep(<<now, open, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings, held,
              moved, claims, gapKept, askedMoved>>)

Told(r) ==
    /\ step[r]["notify"] = "claimed"
    /\ step' = [step EXCEPT ![r]["notify"] = "done"]
    /\ Keep(<<now, open, isEnded, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings, held,
              moved, claims, gapKept, askedMoved>>)

(* The node stops before it wrote an answer: what it knows is the record. A claimed request is asked again with its *)
(* `writeId`, or, without one, is lost: it may have been filed, so it is never asked again.                         *)
Restart(r) ==
    /\ step[r]["request"] = "claimed" /\ retryAt[r] = NoTime
    /\ answer' = [answer EXCEPT ![r] = "none"]
    /\ IF writeId[r] THEN Keep(<<step, isEnded>>) ELSE Done(r)
    /\ Keep(<<now, open, retryAt, writeId, last, notices, filed, closeFailures, took, filings, held, moved,
              claims, gapKept, askedMoved>>)

Unwait(r) ==
    /\ filed' = [filed EXCEPT ![r] = "none"]
    /\ closeFailures' = [closeFailures EXCEPT ![r] = 0]

Answered(r) ==
    /\ filed[r] # "none" /\ held[r] > 0
    /\ held' = [held EXCEPT ![r] = @ - 1]
    /\ Unwait(r)
    /\ Keep(<<now, open, isEnded, step, retryAt, writeId, last, notices, answer, took, filings, moved, claims,
              gapKept, askedMoved>>)

(* The node closes only what it filed: a close that fails CloseTries times lets the request go. *)
Close(r) ==
    /\ filed[r] = "toClose"
    /\ \/ /\ held[r] > 0
          /\ held' = [held EXCEPT ![r] = @ - 1]
          /\ Unwait(r)
       \/ /\ Keep(<<held>>)
          /\ IF closeFailures[r] + 1 >= CloseTries
             THEN Unwait(r)
             ELSE /\ closeFailures' = [closeFailures EXCEPT ![r] = @ + 1]
                  /\ Keep(<<filed>>)
    /\ Keep(<<now, open, isEnded, step, retryAt, writeId, last, notices, answer, took, filings, moved, claims,
              gapKept, askedMoved>>)

TeamClose(r) ==
    /\ held[r] > 0
    /\ held' = [held EXCEPT ![r] = @ - 1]
    /\ Unwait(r)
    /\ Keep(<<now, open, isEnded, step, retryAt, writeId, last, notices, answer, took, filings, moved, claims,
              gapKept, askedMoved>>)

Move ==
    /\ ~moved
    /\ moved' = TRUE
    /\ Keep(<<now, open, isEnded, step, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings,
              held, claims, gapKept, askedMoved>>)

Tick ==
    /\ now < MaxTime
    /\ now' = now + 1
    /\ Keep(<<open, isEnded, step, retryAt, writeId, last, notices, filed, closeFailures, answer, took, filings,
              held, moved, claims, gapKept, askedMoved>>)

Next ==
    \/ \E r \in Rules:
        \/ Read(r) \/ Detach(r) \/ Again(r) \/ Ask(r) \/ Settle(r) \/ Moved(r) \/ Told(r) \/ Restart(r)
        \/ Answered(r) \/ Close(r) \/ TeamClose(r)
        \/ \E a \in Actions: Claim(r, a)
        \* Unnaming `notify` drops only the notice's own step and holds no request: Next takes `request`'s alone.
        \/ Unname(r, "request")
    \/ Move \/ Tick

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* Each breaking takes each action at most once. *)
OncePerBreaking == \A r \in Rules, a \in Actions: claims[r][a] <= 1

(* An action is taken for a rule at most once in PerRule, across breakings and attachments. *)
OncePerRuleBound == gapKept

(* The node's requests that wait, by team and in all, and its notices in any PerRule. *)
TeamBound == \A t \in Teams: Cardinality({r \in Rules : Team(r) = t /\ filed[r] # "none"}) <= PerTeam
NodeBound == Cardinality({r \in Rules : filed[r] # "none"}) <= PerNode
NoticeBound == \A t \in 0..MaxTime: Cardinality({n \in notices : n[2] <= t /\ n[2] + PerRule > t}) <= Notices

(* The runtime files one claimed attempt at most once, whatever answers are lost and however often the node stops. *)
OneFilingPerAttempt == \A r \in Rules: filings[r] <= 1

(* No `ask` goes to a team that moved. *)
NoAskToMovedTeam == ~askedMoved

(* An answer the node holds is of a claim it still has: a breaking that ends while its request is asked keeps the  *)
(* claim, so that a request filed meanwhile is recorded (to be closed) and never left in the team unknown.         *)
KnownAnswer == \A r \in Rules: answer[r] # "none" => step[r]["request"] = "claimed"

(* No request the runtime holds leaves the node's knowledge but by the exits the protocol names: whenever what the  *)
(* node knows of a rule's requests (one it recorded, or a claim the runtime took) drops by more than the runtime's   *)
(* held requests drop, the step is a claimed request lost without a `writeId`, the claim of a team that moved, or a *)
(* close given up after CloseTries.                                                                                *)
Known(r) == (IF filed[r] # "none" THEN 1 ELSE 0) + (IF step[r]["request"] = "claimed" /\ took[r] THEN 1 ELSE 0)
KnownP(r) == (IF filed'[r] # "none" THEN 1 ELSE 0) + (IF step'[r]["request"] = "claimed" /\ took'[r] THEN 1 ELSE 0)
ByDesign(r) ==
    \/ step[r]["request"] = "claimed" /\ ~writeId[r] /\ step'[r]["request"] # "claimed"
    \/ step[r]["request"] = "claimed" /\ IsMoved(r) /\ step'[r]["request"] # "claimed"
    \/ filed[r] = "toClose" /\ filed'[r] = "none" /\ held'[r] = held[r]
NoEscape == [][\A r \in Rules: (Known(r) - KnownP(r)) > (held[r] - held'[r]) => ByDesign(r)]_vars
=============================================================================
