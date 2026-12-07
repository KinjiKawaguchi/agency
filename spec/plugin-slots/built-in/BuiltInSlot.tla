---------------------------- MODULE BuiltInSlot ----------------------------
(* The one place of a plugin built into the node ("The plugins built into the node" of "Plugins" in docs/protocol.md; *)
(* agency#3444): one call of a plugin at a time, a call cancelled at its deadline, and the plugin's place given back   *)
(* only when the call's task has ended. Each action names the code it stands for, in                                  *)
(* crates/agency-adapters/src/plugin_runner/built_in.rs:                                                              *)
(*   TakePlace   BuiltInRunner::place, `lock_owned()`: the plugin's place, waited for; it is then moved into the task  *)
(*               that BuiltInRunner::run spawns, as `_held`, so that the task is what holds it                         *)
(*   Finish      the task's end on its own: it answers, fails or panics, and `_held` drops with it                    *)
(*   Deadline    `tokio::time::timeout(self.limit, &mut task)` runs out: `task.abort()`                               *)
(*   Dropped     the aborted task is dropped at its next await, and `_held` drops with it                              *)
(*   Return      `run` answers: after `task.await` for a cancelled call, so never before the task has ended           *)
(* The 4 places for commands (slots.rs, PluginSlots.tla) are not taken: a built-in call has no process, so there is   *)
(* nothing for them to count, and a built-in plugin is outside that model.                                            *)
EXTENDS Naturals

CONSTANTS Plugins, Twice

(* Every plugin is called once, and Twice a second time, so that a call waits for its plugin's place. *)
Calls == {<<p, 1>> : p \in Plugins} \cup {<<Twice, 2>>}

PluginOf(c) == c[1]

VARIABLES pc, place, task

vars == <<pc, place, task>>

(* No call holds the place. *)
None == <<>>

TypeOK ==
    /\ pc \in [Calls -> {"waitPlace", "running", "aborting", "ended", "returned"}]
    /\ place \in [Plugins -> Calls \cup {None}]
    /\ task \in [Calls -> {"none", "alive", "gone"}]

Init ==
    /\ pc = [c \in Calls |-> "waitPlace"]
    /\ place = [p \in Plugins |-> None]
    /\ task = [c \in Calls |-> "none"]

TakePlace(c) ==
    /\ pc[c] = "waitPlace"
    /\ place[PluginOf(c)] = None
    /\ place' = [place EXCEPT ![PluginOf(c)] = c]
    /\ task' = [task EXCEPT ![c] = "alive"]
    /\ pc' = [pc EXCEPT ![c] = "running"]

Finish(c) ==
    /\ pc[c] = "running"
    /\ task' = [task EXCEPT ![c] = "gone"]
    /\ place' = [place EXCEPT ![PluginOf(c)] = None]
    /\ pc' = [pc EXCEPT ![c] = "ended"]

Deadline(c) ==
    /\ pc[c] = "running"
    /\ pc' = [pc EXCEPT ![c] = "aborting"]
    /\ UNCHANGED <<place, task>>

Dropped(c) ==
    /\ pc[c] = "aborting"
    /\ task[c] = "alive"
    /\ task' = [task EXCEPT ![c] = "gone"]
    /\ place' = [place EXCEPT ![PluginOf(c)] = None]
    /\ UNCHANGED pc

Return(c) ==
    /\ pc[c] \in {"ended", "aborting"}
    /\ task[c] = "gone"
    /\ pc' = [pc EXCEPT ![c] = "returned"]
    /\ UNCHANGED <<place, task>>

Next == \E c \in Calls :
    TakePlace(c) \/ Finish(c) \/ Deadline(c) \/ Dropped(c) \/ Return(c)

Spec == Init /\ [][Next]_vars

Alive == {c \in Calls : task[c] = "alive"}

(* Two calls of one plugin never have a task left at once. *)
OneCallPerPlugin ==
    \A c, d \in Calls : (c /= d /\ PluginOf(c) = PluginOf(d)) => ~(c \in Alive /\ d \in Alive)

(* A plugin's place is held for as long as its call's task is: it is never free beside a task that has not ended. *)
PlaceHeldWhileAlive == \A c \in Calls : task[c] = "alive" => place[PluginOf(c)] = c

(* A call that has answered has no task left, which for a cancelled call means the cancel is done. *)
ReturnedImpliesEnded == \A c \in Calls : pc[c] = "returned" => task[c] = "gone"

(* Every call can end: until each has returned, some step can be taken. *)
NeverStuck == (\A c \in Calls : pc[c] = "returned") \/ ENABLED Next
=============================================================================
