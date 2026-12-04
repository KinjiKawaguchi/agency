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
The model assumes that contract; it does not prove filesystem enumeration, durable
retirement, host wiring or the cancellation of an already dispatched HTTP request.
The message and draft stores and delivery controller have their own models.

Run `python3 -I scripts/ci/check_tla.py --spec-dir spec/android-disconnect --module Disconnect`.
Six deliberate breaks exercise ignored categories, unknown treated as zero,
missing snapshot recheck and stale callback acceptance. JVM criteria separately
exercise cancellation, replaced callbacks, exact identities and the approved words.
