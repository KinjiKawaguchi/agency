# Admitted Android conversations

`TalkAdmission.tla` models one conversation operation, one credential lease and
at most two successive admitted delegates (one renewal). The operation resolves
a client, dispatches, then succeeds or fails while renewal and disconnect may
interleave. It checks safety, not progress or eventual delivery.

| Model | Production operation in `AdmittedHomeNode` |
| --- | --- |
| `Resolve` | `call` selects the current delegate; `talkCall` resolves its conversation API |
| `Dispatch` | the first `requireDelegate` checks the lease and delegate after resolving |
| `Complete` | the second `requireDelegate` refuses stale successful responses |
| `FailSignIn` | `expire` removes admission only for that same current delegate |
| `Renew` | `install` replaces the delegate after keeping a credential |
| `Close` | `CredentialLifecycle.forget` or a replacing `begin` invalidates the lease |

`CurrentAtDispatch` and `CurrentAtCompletion` require a live lease and the same
delegate. `ReplacementSurvives` requires an old failure to leave a replacement
credential intact. Five deliberate breaks produce counterexamples. JVM tests
separately remove these production guards and cover all five conversation
operations, account/guest checks, typed sign-in and ordinary HTTP outcomes.

Assumptions: each lock-protected lease/delegate check is atomic. Dispatch means
the authorization check immediately before invoking the client, not the socket
write; a renewal after that check cannot recall the invocation. The node adapter
checks protocol inputs and reports truthful account metadata; an already
in-flight HTTP request cannot be recalled. The post-call check is the acceptance
point: disconnect after that point does not retroactively invalidate a result.
The model does not prove transport, signatures, credential encryption, filesystem
durability, or UI lifecycle handling. Those boundaries have separate checks.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-talk-admission --module TalkAdmission
```
