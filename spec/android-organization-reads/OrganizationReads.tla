-------------------------- MODULE OrganizationReads --------------------------
EXTENDS Naturals, TLC
VARIABLES live, delegate, epoch, phase, source, safeStart, safeResult, safeExpiry, publishedEpoch, operation
vars == <<live, delegate, epoch, phase, source, safeStart, safeResult, safeExpiry, publishedEpoch, operation>>
Init == /\ operation \in {"chart", "agents", "activity", "tickets", "progress", "teamBudget", "unitBudgets", "fundingAccess", "orgFunding"}
        /\ live = TRUE /\ delegate = 1 /\ epoch = 1
        /\ phase = "idle" /\ source = 0 /\ publishedEpoch = 1
        /\ safeStart = TRUE /\ safeResult = TRUE /\ safeExpiry = TRUE
Resolve == /\ phase = "idle" /\ live /\ delegate # 0
           /\ source' = delegate /\ phase' = "resolved"
           /\ UNCHANGED <<live, delegate, epoch, safeStart, safeResult, safeExpiry, publishedEpoch, operation>>
Dispatch == /\ phase = "resolved" /\ live /\ source = delegate
            /\ phase' = "sent" /\ safeStart' = (live /\ source = delegate /\ delegate # 0)
            /\ UNCHANGED <<live, delegate, epoch, source, safeResult, safeExpiry, publishedEpoch, operation>>
Complete == /\ phase = "sent" /\ live /\ source = delegate
            /\ phase' = "done" /\ safeResult' = (live /\ source = delegate)
            /\ UNCHANGED <<live, delegate, epoch, source, safeStart, safeExpiry, publishedEpoch, operation>>
FailSignIn == /\ phase \in {"resolved", "sent"}
              /\ delegate' = IF live /\ source = delegate THEN 0 ELSE delegate
              /\ safeExpiry' = (delegate' = delegate \/ (live /\ source = delegate))
              /\ phase' = "done"
              /\ UNCHANGED <<live, epoch, source, safeStart, safeResult, publishedEpoch, operation>>
Reject == /\ phase \in {"resolved", "sent"} /\ (~live \/ source # delegate)
          /\ phase' = "done"
          /\ UNCHANGED <<live, delegate, epoch, source, safeStart, safeResult, safeExpiry, publishedEpoch, operation>>
Renew == /\ live /\ epoch < 2 /\ epoch' = epoch + 1 /\ delegate' = epoch'
         /\ publishedEpoch' = epoch'
         /\ UNCHANGED <<live, phase, source, safeStart, safeResult, safeExpiry, operation>>
Close == /\ live /\ live' = FALSE
         /\ UNCHANGED <<delegate, epoch, phase, source, safeStart, safeResult, safeExpiry, publishedEpoch, operation>>
Next == Resolve \/ Dispatch \/ Complete \/ FailSignIn \/ Reject \/ Renew \/ Close
TypeOK == /\ operation \in {"chart", "agents", "activity", "tickets", "progress", "teamBudget", "unitBudgets", "fundingAccess", "orgFunding"}
          /\ live \in BOOLEAN /\ delegate \in 0..2 /\ epoch \in 1..2
          /\ publishedEpoch \in 1..2
          /\ source \in 0..2 /\ phase \in {"idle", "resolved", "sent", "done"}
CurrentAtDispatch == safeStart
CurrentAtCompletion == safeResult
ReplacementSurvives == safeExpiry
PublishedSessionTracksRenewal == publishedEpoch = epoch
Spec == Init /\ [][Next]_vars
=============================================================================
