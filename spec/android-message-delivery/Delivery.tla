---------------------------- MODULE Delivery ----------------------------
EXTENDS Naturals, TLC
VARIABLES phase, durable, current, authorized, old, due, busy, sent,
          evidence, deleted, completion
vars == <<phase, durable, current, authorized, old, due, busy, sent,
          evidence, deleted, completion>>
Init == /\ phase = "new" /\ durable = FALSE /\ current = TRUE
        /\ authorized = TRUE /\ old = FALSE /\ due = TRUE
        /\ busy = FALSE /\ sent = 0 /\ evidence = [safe |-> TRUE, automatic |-> FALSE, old |-> FALSE]
        /\ deleted = FALSE /\ completion = TRUE
Retain == /\ phase = "new" /\ current
          /\ phase' = "queued" /\ durable' = TRUE
          /\ UNCHANGED <<current, authorized, old, due, busy, sent, evidence, deleted, completion>>
Start(manual) ==
    /\ ~busy /\ sent < 2
    /\ IF manual THEN phase = "stopped" ELSE phase = "queued" /\ due /\ ~old
    /\ durable /\ current /\ authorized
    /\ busy' = TRUE /\ sent' = sent + 1
    /\ evidence' = [safe |-> durable /\ current /\ authorized /\ ~deleted,
                    automatic |-> ~manual, old |-> old]
    /\ UNCHANGED <<phase, durable, current, authorized, old, due, deleted, completion>>
Finish(answer) ==
    /\ busy /\ current
    /\ phase' = CASE answer = "accepted" -> "absent"
                     [] answer = "sign-in" -> "paused"
                     [] answer = "retry" -> IF old THEN "stopped" ELSE "queued"
                     [] OTHER -> "terminal"
    /\ durable' = (answer # "accepted")
    /\ due' = FALSE /\ busy' = FALSE /\ completion' = (current /\ ~deleted)
    /\ UNCHANGED <<current, authorized, old, sent, evidence, deleted>>
Preflight(answer) ==
    /\ ~busy /\ current /\ phase = "queued" /\ due /\ ~old
    /\ phase' = CASE answer = "sign-in" -> "paused"
                     [] answer = "retry" -> "queued"
                     [] OTHER -> "terminal"
    /\ due' = FALSE
    /\ UNCHANGED <<durable, current, authorized, old, busy, sent, evidence, deleted, completion>>
Due == /\ ~busy /\ ~due /\ due' = TRUE
       /\ UNCHANGED <<phase, durable, current, authorized, old, busy, sent, evidence, deleted, completion>>
Expire == /\ ~busy /\ old /\ phase \in {"queued", "paused"}
          /\ phase' = "stopped"
          /\ UNCHANGED <<durable, current, authorized, old, due, busy, sent, evidence, deleted, completion>>
SignIn == /\ ~busy /\ current /\ phase = "paused"
          /\ phase' = IF old THEN "stopped" ELSE "queued"
          /\ due' = TRUE /\ authorized' = TRUE
          /\ UNCHANGED <<durable, current, old, busy, sent, evidence, deleted, completion>>
Discard == /\ ~busy /\ current /\ durable
           /\ phase' = "absent" /\ durable' = FALSE /\ deleted' = TRUE
           /\ UNCHANGED <<current, authorized, old, due, busy, sent, evidence, completion>>
Close == /\ current /\ current' = FALSE
         /\ UNCHANGED <<phase, durable, authorized, old, due, busy, sent, evidence, deleted, completion>>
Revoke == /\ authorized /\ authorized' = FALSE
          /\ UNCHANGED <<phase, durable, current, old, due, busy, sent, evidence, deleted, completion>>
Time == /\ ~old /\ old' = TRUE
        /\ UNCHANGED <<phase, durable, current, authorized, due, busy, sent, evidence, deleted, completion>>
Next == Retain \/ Start(FALSE) \/ Start(TRUE) \/ Expire \/ SignIn \/ Discard \/ Close \/ Revoke \/ Time \/ Due
        \/ (\E answer \in {"retry", "sign-in", "unexpected"}: Preflight(answer))
        \/ \E answer \in {"accepted", "sign-in", "retry", "refused", "unexpected"}: Finish(answer)
TypeOK == /\ phase \in {"new", "queued", "stopped", "paused", "terminal", "absent"}
          /\ durable \in BOOLEAN /\ current \in BOOLEAN /\ authorized \in BOOLEAN
          /\ old \in BOOLEAN /\ due \in BOOLEAN /\ busy \in BOOLEAN /\ sent \in 0..2
SafeStart == evidence.safe
AutomaticWithinHour == evidence.automatic => ~evidence.old
NoLateCompletion == completion
DiscardStaysGone == deleted => ~durable
Spec == Init /\ [][Next]_vars
=============================================================================
