# Android disconnect confirmation

`Disconnect.tla` maps `Begin` to `DisconnectGuard.request/confirm`, `Cancel` to
`cancel`, and `Finish` to the inspector callback. `turn` models the identity of
the active inspection. `snapshot` includes decisions, messages, drafts and a
revision; `previous` is the snapshot the person confirmed.

No category that is unreadable or nonempty may be discarded without confirmation
of that exact snapshot. A callback from a cancelled or replaced inspection may
not leave or change the prompt. These are safety properties, not eventual-delivery
claims. The checker exercises three allocated inspection/cancellation identities,
including callbacks arriving out of order, and nine representative snapshots:
empty, known and unknown categories, changed message identities at the same count,
and a changed revision. Repeated callbacks are excluded by removing a completed
ticket; the implementation consumes its ticket before acting.

The inspector must serialize its callback and session invalidation with delivery,
and supply immutable home-wide identities/revisions for all affected accounts.
`Retire` maps to each store removal inside `HostTalkStorage.retireHomes`, called by
`HostModel.removeRetiredScopes`; `Reopen` maps to admission after that cleanup.
The two stores must finish discarding before a new session opens. A failed cleanup
leaves it pending; another attempt may finish it. The model includes two stores
and tests both omitted removals and early admission. No old session writes after
retirement begins: the host invalidates the session and joins its old operations.

`Persist` maps to `FileTalkRetirements.begin`: durable intent precedes credential
and store removal. `Complete` deletes that intent only after all removals succeed.
`Restart` loses volatile progress and reloads the intent; if it remains, both
stores must be retired again before admission. It can occur between either
removal or before/after completion, arbitrarily often within the finite state
space. `intent` is a ghost variable delimiting the durable commit point, not an
extra implementation file. A crash before the first durable intent is outside
this recovery guarantee. File-write failure must start no destructive step.

The model assumes atomic durable marker operations, atomic per-store retirement,
and the inspector contract. It does not prove filesystem enumeration, fsync
semantics, device power-loss behavior, or cancellation of an already dispatched HTTP request.
The message and draft stores and delivery controller have their own models.

Run `python3 -I scripts/ci/check_tla.py`, which checks every model of its `MODELS`, this one included.
Twelve deliberate breaks exercise ignored categories, unknown treated as zero,
missing snapshot recheck, stale callbacks, omitted store retirement, early admission, lost intent, skipped recovery and
premature journal completion. JVM criteria separately
exercise cancellation, replaced callbacks, exact identities and the approved words.

`StartWrite` and `FinishWrite` represent each admitted host's draft and retained
message workers, including blocking I/O that completes after cancellation.
`CloseWriters` maps to `HostMessages.close`; `Persist` requires both closure and
joining its job in `HostModel.disconnect`. `NoWriterAfterRetirement` says no old
writer remains once durable retirement begins. Each kind can have one outstanding
write; the production storage mutex serializes inspection and writers, and the
application owns one host across Activities. The JVM criteria exercise that
ownership, retained bytes before POST, edited drafts during signing, and closed
prompt callbacks. Three additional breaks omit joining, omit closing, or let a
closed session start a writer. This does not undo an HTTP request already sent.
