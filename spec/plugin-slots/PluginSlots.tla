---------------------------- MODULE PluginSlots ----------------------------
(* The slots of the plugin runner ("How a command is run" of "Plugins" in docs/protocol.md; agency#2013, proof 2):  *)
(* at most MaxCalls calls at once, one call of a plugin at a time, and a slot given back only after the call's      *)
(* process group is stopped and reaped. Each action names the code it stands for, in                                 *)
(* crates/agency-adapters/src/plugin_runner/:                                                                         *)
(*   TakeTurn    slots.rs   Slots::take, `turn.lock_owned()`: the plugin's turn, waited for first                  *)
(*   TakeSlot    slots.rs   Slots::take, `acquire_owned()`: one of the MaxCalls slots, waited for second             *)
(*   End         process.rs call: the call answers, fails, writes too much or runs out of time                       *)
(*   Reap        process.rs stop: TERM and a grace (for a call that ran out of time or wrote too much), KILL to the *)
(*                          group, and the command reaped                                                             *)
(*   GiveSlot    slots.rs   Held dropped: its slot first ...                                                          *)
(*   GiveTurn    slots.rs   ... then its plugin's turn                                                                *)
(* A process of the group that was not killed is "live"; the model counts live groups, not calls holding a slot.     *)
(* The model is of a node that runs, so the node's end is no step of it: the turns and slots end with the node, and  *)
(* what its calls started ends within a bound of its own, the reaper's once its parent is no longer the node         *)
(* (reaper.rs, `is_gone`; plugin_runner/tests/node_gone.rs).                                                         *)
(* A plugin built into the node has no process and takes none of these slots: it is outside this model, and its one  *)
(* place is the model of built-in/BuiltInSlot.tla.                                                                    *)
EXTENDS Naturals, FiniteSets

CONSTANTS Plugins, Twice, MaxCalls

(* Every plugin is called once, and Twice a second time, so that a call waits for its plugin's turn. *)
Calls == {<<p, 1>> : p \in Plugins} \cup {<<Twice, 2>>}

PluginOf(c) == c[1]

VARIABLES pc, turn, slots, group

vars == <<pc, turn, slots, group>>

(* No call holds the turn. *)
None == <<>>

TypeOK ==
    /\ pc \in [Calls -> {"waitTurn", "waitSlot", "running", "ending", "slotGiven", "done"}]
    /\ turn \in [Plugins -> Calls \cup {None}]
    /\ slots \subseteq Calls
    /\ group \in [Calls -> {"none", "live", "reaped"}]

Init ==
    /\ pc = [c \in Calls |-> "waitTurn"]
    /\ turn = [p \in Plugins |-> None]
    /\ slots = {}
    /\ group = [c \in Calls |-> "none"]

TakeTurn(c) ==
    /\ pc[c] = "waitTurn"
    /\ turn[PluginOf(c)] = None
    /\ turn' = [turn EXCEPT ![PluginOf(c)] = c]
    /\ pc' = [pc EXCEPT ![c] = "waitSlot"]
    /\ UNCHANGED <<slots, group>>

(* The slot taken is also when the command is spawned: its group is live from here. *)
TakeSlot(c) ==
    /\ pc[c] = "waitSlot"
    /\ Cardinality(slots) < MaxCalls
    /\ slots' = slots \cup {c}
    /\ group' = [group EXCEPT ![c] = "live"]
    /\ pc' = [pc EXCEPT ![c] = "running"]
    /\ UNCHANGED turn

(* The deadline of `process::call` is a timer on the thread that runs the call, so End is a step as long as nothing *)
(* holds that thread: the spawn returns before the command runs, whatever the command does (the reaper closes its   *)
(* copy of the spawn's report of the exec before it starts the command, reaper.rs).                                 *)
End(c) ==
    /\ pc[c] = "running"
    /\ pc' = [pc EXCEPT ![c] = "ending"]
    /\ UNCHANGED <<turn, slots, group>>

Reap(c) ==
    /\ pc[c] = "ending"
    /\ group[c] = "live"
    /\ group' = [group EXCEPT ![c] = "reaped"]
    /\ UNCHANGED <<pc, turn, slots>>

GiveSlot(c) ==
    /\ pc[c] = "ending"
    /\ group[c] = "reaped"
    /\ slots' = slots \ {c}
    /\ pc' = [pc EXCEPT ![c] = "slotGiven"]
    /\ UNCHANGED <<turn, group>>

GiveTurn(c) ==
    /\ pc[c] = "slotGiven"
    /\ turn' = [turn EXCEPT ![PluginOf(c)] = None]
    /\ pc' = [pc EXCEPT ![c] = "done"]
    /\ UNCHANGED <<slots, group>>

Next == \E c \in Calls :
    TakeTurn(c) \/ TakeSlot(c) \/ End(c) \/ Reap(c) \/ GiveSlot(c) \/ GiveTurn(c)

Spec == Init /\ [][Next]_vars

Live == {c \in Calls : group[c] = "live"}

(* No more than MaxCalls commands have a process left at once. *)
AtMostMaxCalls == Cardinality(Live) <= MaxCalls

(* Two calls of one plugin never have a process left at once. *)
OneCallPerPlugin ==
    \A c, d \in Calls : (c /= d /\ PluginOf(c) = PluginOf(d)) => ~(c \in Live /\ d \in Live)

(* Every call can end: until each is done, some step can be taken. *)
NeverStuck == (\A c \in Calls : pc[c] = "done") \/ ENABLED Next
=============================================================================
