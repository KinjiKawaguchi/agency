--------------------------- MODULE VoiceCapture ---------------------------
EXTENDS Naturals, FiniteSets, TLC
VARIABLES language, choices, consents, available, enabled, permission, visible, mode, epoch, closed,
          active, nextId, leases, selected, resources, closing, pending,
          isFinal, writes, startOK, deliveryOK, cancelled, callbackOK, sending, sent, sendOK
vars == <<language, choices, consents, available, enabled, permission, visible, mode, epoch, closed,
          active, nextId, leases, selected, resources, closing, pending,
          isFinal, writes, startOK, deliveryOK, cancelled, callbackOK, sending, sent, sendOK>>
Ids == 0..1
None == 2
Allowed == enabled /\ permission /\ visible /\ available[mode] /\ (mode = 0 \/ consents[language])
Authorized == enabled /\ permission /\ visible /\ available[choices[language]]
              /\ (choices[language] = 0 \/ consents[language])
Init == /\ sending = FALSE /\ sent = FALSE /\ sendOK = TRUE
        /\ language \in 0..1 /\ choices \in [0..1 -> 0..1]
        /\ consents \in [0..1 -> BOOLEAN] /\ available \in [0..1 -> BOOLEAN]
        /\ enabled \in BOOLEAN
        /\ permission \in BOOLEAN /\ visible \in BOOLEAN /\ mode = choices[language]
        /\ epoch = 0 /\ closed = FALSE /\ active = None /\ nextId = 0
        /\ leases = [i \in Ids |-> 0] /\ selected = [i \in Ids |-> mode]
        /\ resources = {} /\ closing = None /\ pending = None
        /\ isFinal = FALSE /\ writes = [i \in Ids |-> 0]
        /\ startOK = TRUE /\ deliveryOK = TRUE /\ cancelled = {} /\ callbackOK = TRUE

Press == /\ nextId < 2 /\ active = None /\ closing = None /\ pending = None
         /\ ~closed /\ Allowed /\ ~sending
         /\ active' = nextId /\ nextId' = nextId + 1
         /\ leases' = [leases EXCEPT ![nextId] = epoch]
         /\ selected' = [selected EXCEPT ![nextId] = mode]
         /\ resources' = resources \cup {nextId}
         /\ startOK' = (startOK /\ Authorized /\ mode = choices[language] /\ ~closed)
         /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, epoch,
                        closed, closing, pending, isFinal, writes, deliveryOK, cancelled, callbackOK>>

\* A different home/account/session/conversation/edit/language is a new lease.
Change == /\ epoch = 0 /\ epoch' = 1
          /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, closed,
                         active, nextId, leases, selected, resources, closing,
                         pending, isFinal, writes, startOK, deliveryOK, cancelled, callbackOK>>
Revoke == /\ permission /\ permission' = FALSE
          /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, visible, mode, epoch, closed,
                         active, nextId, leases, selected, resources, closing,
                         pending, isFinal, writes, startOK, deliveryOK, cancelled, callbackOK, cancelled, callbackOK>>

Stop == /\ (active # None \/ pending # None)
        /\ closing' = IF active # None THEN active ELSE closing
        /\ active' = None /\ pending' = None
        /\ cancelled' = cancelled \cup ({active, pending} \ {None})
        /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, epoch,
                       closed, nextId, leases, selected, resources, isFinal,
                       writes, startOK, deliveryOK, callbackOK>>
Close == /\ ~closed /\ closed' = TRUE
         /\ closing' = IF active # None THEN active ELSE closing
         /\ active' = None /\ pending' = None
         /\ cancelled' = cancelled \cup resources
        /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, epoch,
                        nextId, leases, selected, resources, isFinal,
                        writes, startOK, deliveryOK, callbackOK, callbackOK>>
Release == /\ closing # None /\ resources' = resources \ {closing}
           /\ closing' = None
           /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, epoch,
                          closed, active, nextId, leases, selected, pending,
                          isFinal, writes, startOK, deliveryOK, callbackOK, callbackOK, cancelled, callbackOK>>

Result(id, final) == /\ id = active /\ leases[id] = epoch /\ Allowed /\ ~closed
                    /\ final
                    /\ pending' = id /\ isFinal' = final
                    /\ closing' = id /\ active' = None
                    /\ callbackOK' = (callbackOK /\ id = active /\ leases[id] = epoch /\ id \notin cancelled)
                    /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode,
                                   epoch, closed, nextId, leases, selected,
                                   resources, writes, startOK, deliveryOK, cancelled>>
Commit == /\ pending # None /\ closing = None
          /\ leases[pending] = epoch /\ Allowed /\ ~closed
          /\ writes' = [writes EXCEPT ![pending] = @ + 1]
          /\ deliveryOK' = (deliveryOK /\ leases[pending] = epoch
                           /\ Allowed /\ ~closed /\ isFinal /\ pending \notin resources /\ pending \notin cancelled)
          /\ pending' = None
          /\ UNCHANGED <<sending, sent, sendOK, language, choices, consents, available, enabled, permission, visible, mode, epoch,
                         closed, active, nextId, leases, selected, resources,
                         closing, isFinal, startOK, cancelled, cancelled, callbackOK>>
\* The host invalidates first, waits for cleanup, then invokes the signing callback.
BeginSend == /\ ~sending /\ ~sent /\ ~closed
             /\ sending' = TRUE
             /\ closing' = IF active # None THEN active ELSE closing
             /\ active' = None /\ pending' = None
             /\ cancelled' = cancelled \cup ({active, pending} \ {None})
             /\ UNCHANGED <<language, choices, consents, available, enabled, permission, visible,
                            mode, epoch, closed, nextId, leases, selected, resources, isFinal,
                            writes, startOK, deliveryOK, callbackOK, sent, sendOK>>
Submit == /\ sending /\ closing = None /\ active = None /\ pending = None /\ ~closed
          /\ sending' = FALSE /\ sent' = TRUE
          /\ sendOK' = (sendOK /\ resources = {} /\ active = None /\ pending = None)
          /\ UNCHANGED <<language, choices, consents, available, enabled, permission, visible,
                         mode, epoch, closed, active, nextId, leases, selected, resources, closing,
                         pending, isFinal, writes, startOK, deliveryOK, cancelled, callbackOK>>
Next == BeginSend \/ Submit \/ Press \/ Change \/ Revoke \/ Stop \/ Close \/ Release \/ Commit
        \/ (\E id \in Ids, final \in BOOLEAN : Result(id, final))
Spec == Init /\ [][Next]_vars

TypeOK == /\ active \in 0..2 /\ nextId \in 0..2 /\ epoch \in 0..1
          /\ closing \in 0..2 /\ pending \in 0..2 /\ resources \subseteq Ids
          /\ leases \in [Ids -> 0..1] /\ selected \in [Ids -> 0..1]
          /\ writes \in [Ids -> Nat]
GatedStart == startOK
CurrentCallback == callbackOK
SelectedMode == \A i \in Ids : selected[i] = choices[language]
CurrentFinalOnly == deliveryOK
AtMostOnce == \A i \in Ids : writes[i] <= 1
StoppedBeforeSend == sendOK
OneRecognizer == Cardinality(resources) <= 1
=============================================================================
