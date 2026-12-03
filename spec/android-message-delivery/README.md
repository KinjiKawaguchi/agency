# Android signed-message delivery

`Delivery.tla` models one `MessageDelivery` controller, with one opaque signed
message and at most two sends. Time is either before or at/after the one-hour
limit. The document never changes; cryptography belongs to the native verifier
and signing proofs. The model checks safety, not delivery or timer liveness.

| Model | Production operation |
| --- | --- |
| `Retain` | `keep` completes durable retention before delivery |
| `Start(FALSE)` | `advance` checks due time, lifetime, session and current authority |
| `Start(TRUE)` | `retry` sends the same locally stopped document explicitly |
| `Finish` | `deliver` applies the typed outcome only while the session is current |
| `Preflight` | a failed authority read schedules retry, pauses for sign-in or stops without POST |
| `Due` | the backoff timer reaches its scheduled time |
| `Preflight` | an authority-read failure pauses, schedules retry or retains an unexpected row without POST |
| `Due` | the host timer reaches the scheduled retry |
| `Expire` | `expire` stops automatic tries after one hour without deleting the row |
| `SignIn` | `signedIn` resumes only after admission; expired rows stay stopped |
| `Discard` | `discard` shares the controller mutex with delivery |
| `Close`, `Revoke`, `Time` | external session invalidation, revoked authority and passing time |

Properties:
- `SafeStart`: every send starts with durable material, current session and
  authority, and no preceding discard.
- `AutomaticWithinHour`: only an explicit retry may send an old signature.
- `NoLateCompletion`: a response after session closure cannot change the queue.
- `DiscardStaysGone`: a discarded message cannot be restored by a late response.

Six deliberate breaks must produce counterexamples. JVM criteria and mutants
separately cover the corresponding production guards. Real-file JVM tests cover
CAS revisions, retention before POST, reopening, exact-write reconciliation after
an indeterminate sync, backoff, pause/resume and cancellation. The retention model
covers generations, revisions, retirement and interrupted cleanup separately.

Assumptions: store commits are atomic and durable; an authority callback reports
current admission; a host owns one controller and cancels/joins its worker before
retiring its home. Authorization is checked immediately before dispatch; a
request already dispatched cannot be withdrawn. No claim is made about remote
receipt, server-side deduplication, multiple app processes, wall-clock rollback
or fairness. The finite model abstracts the queue to one message and due time to
a Boolean; multiple rows and exact milliseconds are checked by JVM tests.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-message-delivery --module Delivery
```
