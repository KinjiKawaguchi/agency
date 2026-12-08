--------------------------- MODULE RuleRequestWrite ---------------------------
(* One attempt of a broken rule's `request` between the node and its team's runtime ("When a rule breaks" of       *)
(* "Plugins" in docs/protocol.md; agency#3449): however the answers are lost, the node stops, the runtime forgets  *)
(* its record of a `writeId`, stops listing `writeId`, or the words of the request change, the runtime files the   *)
(* attempt at most once, never hears again a `writeId` it refused with 429, and a request it filed leaves the     *)
(* node's knowledge only by the exits the protocol names. RuleBreakings.tla (spec/rule-breakings) assumes this of  *)
(* a runtime that takes a `writeId`; this model proves it from the runtime's record and the node's own bounds. Each *)
(* action names the code it stands for, in crates/agency-core/src/plugins/rule_requests.rs (the request flow),     *)
(* plugins/breakings/ and ports/runtime.rs:                                                                        *)
(*   Ask      rule_requests.rs `request`: `checked` describes the runtime afresh (`described_now`) and makes no    *)
(*            call when that fails, `claim` writes the key, `firstCallAt` and the words into the claim under the   *)
(*            lock before the first call of each key (steps.rs `claimed`; after a 429, `settled` clears them so    *)
(*            that the next `claimed` writes a new key), and TeamRuntime::node_ask (ports/runtime.rs) sends them;  *)
(*            a resend sends them as kept, within Bound of the key's first call, and only when the fresh describe  *)
(*            still lists `writeId`. The model sets the claim inside Ask, one atomic step                          *)
(*   Settle   steps.rs `settled`, from attempt.rs `outcome_of`: `Filed`; `Refused429` (nothing written: a new      *)
(*            key, a new first call); `Retry` (no answer, with a key); `Ended` (refused; no answer without a       *)
(*            key; `writeId` reused)                                                                               *)
(*   Expire   rule_requests.rs `claim` with attempt.rs `is_past_resend`: a claim past Bound from its key's first   *)
(*            call ends, lost                                                                                      *)
(*   GiveUp   rule_requests.rs `claim`: a resend whose fresh describe (`described_now`) no longer lists `writeId`  *)
(*            ends, lost                                                                                           *)
(*   Restart  attempt.rs `restarted`: the node stops, and what it knows is the record (the claim, its key, its     *)
(*            first call and its words)                                                                            *)
(*   Forget   the runtime drops its record of a key, no sooner than RecordTTL after it                          *)
(*   Unlist   the runtime is replaced by one that does not know `writeId`: it keeps no record and files         *)
(*            whatever it is asked                                                                              *)
(*   Rename   the definition's label of the unit changes, and with it the words a new call would send           *)
(*   Tick     the node's clock moves on                                                                         *)
(*                                                                                                                  *)
(* Proved, for every interleaving within RuleRequestWrite.cfg's bounds: OneFilingPerAttempt, NoRefusedKeyAgain    *)
(* and NoEscape. The clock runs to MaxTime = 3 with RetryAfter = 1, Bound = 2 and RecordTTL = 3, so that a key is *)
(* resent, its bound passes, and the runtime forgets it within a behaviour.                                         *)
(*                                                                                                                  *)
(* Assumed: Bound <= RecordTTL, and in the real numbers Bound plus one call (20 seconds) is under RecordTTL (45   *)
(* minutes against the runtime's hour), since the model's Ask is atomic and a real call is not; the fresh         *)
(* describe is of the runtime that takes the call; the team's runtime keeps its record of a key for RecordTTL     *)
(* from the key's first call, across a restart and across a replacement of the runtime (replacing the runtime's   *)
(* command is the owner's own change, and a resend within Bound to a runtime that has no record of the key may    *)
(* file twice); a runtime that lists `writeId` answers a resend with the same words with what it did, one with    *)
(* other words with 409 (no run), and repeats a 429 for the same key; a 429 wrote nothing; the clock does not go  *)
(* back. Not modelled: other rules and teams (RuleBreakings.tla), the close of a filed request.                   *)
EXTENDS Integers

CONSTANTS RetryAfter, Bound, RecordTTL, MaxTime

ASSUME Bound <= RecordTTL

NoTime == -100
Times == {NoTime} \cup (0..MaxTime + RecordTTL)

VARIABLES now, step, usesKey, lists, firstCall, retryAt, answer, kept, words, rtKey, rtSince, rtWords, filings,
          settled429, askedRefused

vars == <<now, step, usesKey, lists, firstCall, retryAt, answer, kept, words, rtKey, rtSince, rtWords, filings,
          settled429, askedRefused>>

(* step: the node's claim ("claimed"), the request recorded ("filed"), refused, or lost. usesKey: the claim was   *)
(* made with a `writeId`. lists: the runtime lists `writeId` now. kept: the words kept in the claim; words: the    *)
(* words a call would send now. rtKey, rtSince, rtWords: the runtime's record of the current key, when it made it, *)
(* and the words it came with. filings: how many times the runtime filed the attempt. settled429 (the node's last  *)
(* step wrote a 429) and askedRefused are the model's own record, not the node's.                                  *)
TypeOK ==
    /\ now \in 0..MaxTime
    /\ step \in {"claimed", "filed", "refused", "lost"}
    /\ usesKey \in BOOLEAN
    /\ lists \in BOOLEAN
    /\ firstCall \in Times
    /\ retryAt \in Times
    /\ answer \in {"none", "filed", "busy", "refused", "silent", "reused"}
    /\ kept \in 0..1
    /\ words \in 0..1
    /\ rtKey \in {"none", "filed", "refused"}
    /\ rtSince \in Times
    /\ rtWords \in 0..1
    /\ filings \in 0..3
    /\ settled429 \in BOOLEAN
    /\ askedRefused \in BOOLEAN

Init ==
    /\ now = 0
    /\ step = "claimed"
    /\ lists \in BOOLEAN
    /\ usesKey = lists
    /\ firstCall = NoTime
    /\ retryAt = NoTime
    /\ answer = "none"
    /\ kept = 0
    /\ words = 0
    /\ rtKey = "none"
    /\ rtSince = NoTime
    /\ rtWords = 0
    /\ filings = 0
    /\ settled429 = FALSE
    /\ askedRefused = FALSE

Keep(names) == UNCHANGED names

IsResend == usesKey /\ firstCall # NoTime
IsDue == step = "claimed" /\ answer = "none" /\ (retryAt = NoTime \/ retryAt <= now)

(* The words a call sends: the current ones on a key's first call, those kept in the claim on a resend. *)
Sent == IF firstCall = NoTime THEN words ELSE kept

(* A runtime that takes no `writeId` (or does not know it) files what it is asked, or answers without filing. *)
PlainAnswer ==
    \/ /\ answer' \in {"filed", "silent"}
       /\ filings' = filings + 1
    \/ /\ answer' \in {"busy", "refused", "silent"}
       /\ Keep(<<filings>>)

(* A runtime that takes a `writeId` answers from its record of the key. *)
KeyedAnswer ==
    \/ /\ rtKey = "filed" /\ Sent = rtWords
       /\ answer' \in {"filed", "silent"}
       /\ Keep(<<filings, rtKey, rtSince, rtWords, askedRefused>>)
    \/ /\ rtKey = "filed" /\ Sent # rtWords
       /\ answer' = "reused"
       /\ Keep(<<filings, rtKey, rtSince, rtWords, askedRefused>>)
    \/ /\ rtKey = "refused"
       /\ answer' = "busy"
       /\ askedRefused' = (askedRefused \/ settled429)
       /\ Keep(<<filings, rtKey, rtSince, rtWords>>)
    \/ /\ rtKey = "none"
       /\ answer' \in {"filed", "silent"}
       /\ filings' = filings + 1
       /\ rtKey' = "filed" /\ rtSince' = now /\ rtWords' = Sent
       /\ Keep(<<askedRefused>>)
    \/ /\ rtKey = "none"
       /\ answer' = "busy"
       /\ rtKey' = "refused" /\ rtSince' = now
       /\ Keep(<<filings, rtWords, askedRefused>>)
    \/ /\ rtKey = "none"
       /\ answer' \in {"refused", "silent"}
       /\ Keep(<<filings, rtKey, rtSince, rtWords, askedRefused>>)

Ask ==
    /\ IsDue
    /\ IsResend => (now < firstCall + Bound /\ lists)
    /\ retryAt' = NoTime
    /\ firstCall' = IF firstCall = NoTime THEN now ELSE firstCall
    /\ kept' = Sent
    /\ settled429' = FALSE
    /\ IF lists /\ usesKey
       THEN KeyedAnswer
       ELSE PlainAnswer /\ Keep(<<rtKey, rtSince, rtWords, askedRefused>>)
    /\ Keep(<<now, step, usesKey, lists, words>>)

(* After a 429 the claim draws a new key: its first call is still to come, and the runtime has no record of it. *)
NewKey ==
    /\ firstCall' = NoTime
    /\ rtKey' = "none"
    /\ rtSince' = NoTime

Settle ==
    /\ step = "claimed" /\ answer # "none"
    /\ answer' = "none"
    /\ settled429' = (answer = "busy")
    /\ CASE answer = "filed" ->
              /\ step' = "filed"
              /\ Keep(<<retryAt, firstCall, rtKey, rtSince>>)
         [] answer = "busy" ->
              /\ retryAt' = now + RetryAfter
              /\ NewKey
              /\ Keep(<<step>>)
         [] answer = "silent" /\ usesKey ->
              /\ retryAt' = now + RetryAfter
              /\ Keep(<<step, firstCall, rtKey, rtSince>>)
         [] answer = "refused" ->
              /\ step' = "refused"
              /\ Keep(<<retryAt, firstCall, rtKey, rtSince>>)
         [] OTHER ->
              /\ step' = "lost"
              /\ Keep(<<retryAt, firstCall, rtKey, rtSince>>)
    /\ Keep(<<now, usesKey, lists, kept, words, rtWords, filings, askedRefused>>)

Expire ==
    /\ step = "claimed" /\ answer = "none" /\ IsResend /\ now >= firstCall + Bound
    /\ step' = "lost"
    /\ Keep(<<now, usesKey, lists, firstCall, retryAt, answer, kept, words, rtKey, rtSince, rtWords, filings,
              settled429, askedRefused>>)

GiveUp ==
    /\ IsDue /\ IsResend /\ ~lists
    /\ step' = "lost"
    /\ Keep(<<now, usesKey, lists, firstCall, retryAt, answer, kept, words, rtKey, rtSince, rtWords, filings,
              settled429, askedRefused>>)

(* What the node held in memory goes; a claim without a key whose call was made may have been filed: lost. *)
Restart ==
    /\ step = "claimed"
    /\ answer' = "none"
    /\ step' = IF usesKey \/ firstCall = NoTime THEN step ELSE "lost"
    /\ Keep(<<now, usesKey, lists, firstCall, retryAt, kept, words, rtKey, rtSince, rtWords, filings,
              settled429, askedRefused>>)

Forget ==
    /\ rtKey # "none" /\ now >= rtSince + RecordTTL
    /\ rtKey' = "none"
    /\ rtSince' = NoTime
    /\ Keep(<<now, step, usesKey, lists, firstCall, retryAt, answer, kept, words, rtWords, filings, settled429,
              askedRefused>>)

Unlist ==
    /\ lists
    /\ lists' = FALSE
    /\ rtKey' = "none"
    /\ rtSince' = NoTime
    /\ Keep(<<now, step, usesKey, firstCall, retryAt, answer, kept, words, rtWords, filings, settled429, askedRefused>>)

Rename ==
    /\ words = 0
    /\ words' = 1
    /\ Keep(<<now, step, usesKey, lists, firstCall, retryAt, answer, kept, rtKey, rtSince, rtWords, filings,
              settled429, askedRefused>>)

Tick ==
    /\ now < MaxTime
    /\ now' = now + 1
    /\ Keep(<<step, usesKey, lists, firstCall, retryAt, answer, kept, words, rtKey, rtSince, rtWords, filings,
              settled429, askedRefused>>)

Next == Ask \/ Settle \/ Expire \/ GiveUp \/ Restart \/ Forget \/ Unlist \/ Rename \/ Tick

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* The runtime files the attempt at most once, whatever answers are lost and however often the node stops. *)
OneFilingPerAttempt == filings <= 1

(* A key whose 429 the node wrote is never sent again: the runtime would answer 429 again for an hour, and the      *)
(* claim would end at its bound with nothing filed. A 429 the node did not write before it stopped is met once     *)
(* more, and that one draws the new key.                                                                            *)
NoRefusedKeyAgain == ~askedRefused

(* A claim the runtime filed ends without its id only by the exits the protocol names: a runtime without          *)
(* `writeId`, one that no longer lists it, or the key's bound passed.                                             *)
ByDesign == ~usesKey \/ ~lists \/ (firstCall # NoTime /\ now >= firstCall + Bound)
NoEscape == [][step = "claimed" /\ step' \in {"refused", "lost"} /\ filings > 0 => ByDesign]_vars
=============================================================================
