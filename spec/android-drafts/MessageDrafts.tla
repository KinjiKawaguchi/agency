---------------------------- MODULE MessageDrafts ----------------------------
(* FileMessageDraftStore: Read = read ticket; Write = compare-and-set write;
   OtherEdit = another writer's fresh read/write; Recover = replaceUnreadable;
   Corrupt = a record becomes unreadable; Retire = removeHome;
   Crash = process restart. Each operation holds the process-wide store lock.
   generation is the home's UUID; revision is a record's UUID (including empty
   tombstones). Monotonic integers stand for collision-free UUIDs. Disk writes
   are atomic replacements; file/directory sync and parsing are tested in JVM
   tests, not proved here. Text is opaque; zero is empty, one nonempty, two unreadable. No liveness,
   encryption, signatures, Android host wiring or multi-process access is proved. *)
EXTENDS Naturals, TLC
CONSTANTS Homes, Keys, MaxRevision, MaxGeneration
VARIABLES generation, revision, text, ticket, fresh, advanced, retired, isolated
vars == <<generation, revision, text, ticket, fresh, advanced, retired, isolated>>
NoTicket == [active |-> FALSE, home |-> CHOOSE h \in Homes: TRUE,
             key |-> CHOOSE k \in Keys: TRUE, generation |-> 0, revision |-> 0, recovery |-> FALSE]
Init == /\ generation = [h \in Homes |-> 0]
        /\ revision = [h \in Homes |-> [k \in Keys |-> 0]]
        /\ text = [h \in Homes |-> [k \in Keys |-> 0]]
        /\ ticket = NoTicket
        /\ fresh = TRUE /\ advanced = TRUE /\ retired = TRUE /\ isolated = TRUE
Read(h, k) == /\ ticket' = [active |-> TRUE, home |-> h, key |-> k,
                             generation |-> generation[h], revision |-> revision[h][k], recovery |-> (text[h][k] = 2)]
              /\ UNCHANGED <<generation, revision, text, fresh, advanced, retired, isolated>>
CanWrite == ticket.generation = generation[ticket.home]
            /\ ticket.revision = revision[ticket.home][ticket.key]
            /\ text[ticket.home][ticket.key] # 2
Write(value) ==
    LET h == ticket.home k == ticket.key IN
    /\ ticket.active /\ ~ticket.recovery /\ revision[h][k] < MaxRevision
    /\ IF CanWrite THEN
        /\ text' = [text EXCEPT ![h][k] = value]
        /\ revision' = [revision EXCEPT ![h][k] = @ + 1]
        /\ fresh' = (fresh /\ ticket.generation = generation[h] /\ ticket.revision = revision[h][k])
        /\ advanced' = (advanced /\ revision'[h][k] > revision[h][k])
        /\ isolated' = (isolated /\ \A other \in Homes, key \in Keys:
             (other # h \/ key # k) => text'[other][key] = text[other][key])
       ELSE UNCHANGED <<text, revision, fresh, advanced, isolated>>
    /\ UNCHANGED <<ticket, generation, retired>>

(* An unreadable record can be replaced only on an explicit edit. A repaired
   record or a retired home invalidates the recovery ticket. *)
Recover(value) ==
    LET h == ticket.home k == ticket.key IN
    /\ ticket.active /\ ticket.recovery /\ revision[h][k] < MaxRevision
    /\ ticket.generation = generation[h] /\ text[h][k] = 2
    /\ text' = [text EXCEPT ![h][k] = value]
    /\ revision' = [revision EXCEPT ![h][k] = @ + 1]
    /\ fresh' = (fresh /\ ticket.generation = generation[h] /\ text[h][k] = 2)
    /\ advanced' = (advanced /\ revision'[h][k] > revision[h][k])
    /\ isolated' = (isolated /\ \A other \in Homes, key \in Keys:
         (other # h \/ key # k) => text'[other][key] = text[other][key])
    /\ UNCHANGED <<ticket, generation, retired>>
Corrupt(h, k) ==
    /\ text' = [text EXCEPT ![h][k] = 2]
    /\ UNCHANGED <<generation, revision, ticket, fresh, advanced, retired, isolated>>

OtherEdit(h, k, value) ==
    /\ revision[h][k] < MaxRevision
    /\ text' = [text EXCEPT ![h][k] = value]
    /\ revision' = [revision EXCEPT ![h][k] = @ + 1]
    /\ UNCHANGED <<generation, ticket, fresh, advanced, retired, isolated>>
Retire(h) ==
    /\ generation[h] < MaxGeneration
    /\ generation' = [generation EXCEPT ![h] = @ + 1]
    /\ revision' = [revision EXCEPT ![h] = [k \in Keys |-> 0]]
    /\ text' = [text EXCEPT ![h] = [k \in Keys |-> 0]]
    /\ retired' = (retired /\ generation'[h] > generation[h])
    /\ isolated' = (isolated /\ \A other \in Homes: other # h => text'[other] = text[other])
    /\ UNCHANGED <<ticket, fresh, advanced>>
Crash == /\ ticket' = NoTicket
         /\ UNCHANGED <<generation, revision, text, fresh, advanced, retired, isolated>>
Next == (\E h \in Homes, k \in Keys: Read(h, k))
        \/ (\E v \in {0, 1}: Write(v) \/ Recover(v))
        \/ (\E h \in Homes, k \in Keys: Corrupt(h, k))
        \/ (\E h \in Homes, k \in Keys, v \in {0, 1}: OtherEdit(h, k, v))
        \/ (\E h \in Homes: Retire(h)) \/ Crash
Spec == Init /\ [][Next]_vars
TypeOK == /\ generation \in [Homes -> 0..MaxGeneration]
          /\ revision \in [Homes -> [Keys -> 0..MaxRevision]]
          /\ text \in [Homes -> [Keys -> {0, 1, 2}]]
          /\ fresh \in BOOLEAN /\ advanced \in BOOLEAN /\ retired \in BOOLEAN /\ isolated \in BOOLEAN
FreshOnly == fresh
EveryWriteAdvances == advanced
RetirementAdvances == retired
OnlyTheTargetChanges == isolated
=============================================================================
