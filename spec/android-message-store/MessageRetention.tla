-------------------------- MODULE MessageRetention --------------------------
(* FileMessageStore: Read obtains a generation/revision ticket; Commit replaces
   one account's entire queue; OtherCommit is a concurrent writer with a fresh
   ticket; Retire replaces the home generation before Cleanup deletes records.
   Reopen models process loss. Atomic durable replacements and a single shared
   monitor are assumptions, checked at the file boundary by JVM tests. *)
EXTENDS Naturals, TLC
CONSTANTS Homes, Accounts, MaxGeneration, MaxRevision
VARIABLES generation, records, ticket, fresh, advances, isolated, retired
vars == <<generation, records, ticket, fresh, advances, isolated, retired>>
Empty(g) == [generation |-> g, revision |-> 0, body |-> 0]
NoTicket == [active |-> FALSE, home |-> CHOOSE h \in Homes: TRUE,
            account |-> CHOOSE a \in Accounts: TRUE, generation |-> 0, revision |-> 0]
Visible(h, a) == IF records[h][a].generation = generation[h]
                THEN records[h][a] ELSE Empty(generation[h])
Init == /\ generation = [h \in Homes |-> 0]
        /\ records = [h \in Homes |-> [a \in Accounts |-> Empty(0)]]
        /\ ticket = NoTicket
        /\ fresh = TRUE /\ advances = TRUE /\ isolated = TRUE /\ retired = TRUE
Read(h, a) ==
    /\ ticket' = [active |-> TRUE, home |-> h, account |-> a,
                  generation |-> generation[h], revision |-> Visible(h, a).revision]
    /\ UNCHANGED <<generation, records, fresh, advances, isolated, retired>>
CanCommit == ticket.generation = generation[ticket.home]
             /\ ticket.revision = Visible(ticket.home, ticket.account).revision
Commit(body) ==
    LET h == ticket.home a == ticket.account before == Visible(h, a) IN
    /\ ticket.active /\ before.revision < MaxRevision
    /\ IF CanCommit THEN
        /\ records' = [records EXCEPT ![h][a] =
             [generation |-> generation[h], revision |-> before.revision + 1, body |-> body]]
        /\ fresh' = (fresh /\ ticket.generation = generation[h] /\ ticket.revision = before.revision)
        /\ advances' = (advances /\ records'[h][a].revision > before.revision)
        /\ isolated' = (isolated /\ \A other \in Homes, acct \in Accounts:
             (other # h \/ acct # a) => records'[other][acct] = records[other][acct])
       ELSE UNCHANGED <<records, fresh, advances, isolated>>
    /\ UNCHANGED <<generation, ticket, retired>>
OtherCommit(h, a, body) ==
    /\ Visible(h, a).revision < MaxRevision
    /\ records' = [records EXCEPT ![h][a] =
         [generation |-> generation[h], revision |-> Visible(h, a).revision + 1, body |-> body]]
    /\ UNCHANGED <<generation, ticket, fresh, advances, isolated, retired>>
Retire(h) ==
    /\ generation[h] < MaxGeneration
    /\ generation' = [generation EXCEPT ![h] = @ + 1]
    /\ retired' = (retired /\ generation'[h] > generation[h])
    /\ isolated' = (isolated /\ \A other \in Homes: other # h => generation'[other] = generation[other])
    /\ UNCHANGED <<records, ticket, fresh, advances>>
Cleanup(h, a) ==
    /\ records[h][a].generation # generation[h]
    /\ records' = [records EXCEPT ![h][a] = Empty(generation[h])]
    /\ UNCHANGED <<generation, ticket, fresh, advances, isolated, retired>>
Reopen == /\ ticket' = NoTicket
          /\ UNCHANGED <<generation, records, fresh, advances, isolated, retired>>
Next == (\E h \in Homes, a \in Accounts: Read(h, a) \/ Cleanup(h, a))
        \/ (\E b \in {0, 1}: Commit(b))
        \/ (\E h \in Homes, a \in Accounts, b \in {0, 1}: OtherCommit(h, a, b))
        \/ (\E h \in Homes: Retire(h)) \/ Reopen
Spec == Init /\ [][Next]_vars
TypeOK == /\ generation \in [Homes -> 0..MaxGeneration]
          /\ records \in [Homes -> [Accounts ->
               [generation: 0..MaxGeneration, revision: 0..MaxRevision, body: {0, 1}]]]
          /\ fresh \in BOOLEAN /\ advances \in BOOLEAN /\ isolated \in BOOLEAN /\ retired \in BOOLEAN
FreshOnly == fresh
ClearAdvancesToo == advances
OnlyTargetChanges == isolated
RetirementInvalidates == retired
=============================================================================
