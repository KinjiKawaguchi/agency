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
`Retire` maps to `HostTalkStorage.removeHome`, called by
`HostModel.removeRetiredScopes`; `Reopen` maps to admission after that cleanup.
The two stores must finish discarding before a new session opens. A failed cleanup
leaves it pending; another attempt may finish it. The model includes two stores
and tests both omitted removals and early admission. No old session writes after
retirement begins: the host invalidates the session and joins its old operations.

The model assumes atomic per-store retirement and the inspector contract. It does
not prove filesystem enumeration, durable sync, process-death recovery between
store retirements, or cancellation of an already dispatched HTTP request.
The message and draft stores and delivery controller have their own models.

Run `python3 -I scripts/ci/check_tla.py --spec-dir spec/android-disconnect --module Disconnect`.
Nine deliberate breaks exercise ignored categories, unknown treated as zero,
missing snapshot recheck, stale callbacks, omitted store retirement and early admission. JVM criteria separately
exercise cancellation, replaced callbacks, exact identities and the approved words.
