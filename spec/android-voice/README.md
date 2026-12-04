# Android voice capture

`VoiceCapture.tla` models the resource and callback lifetime in
`android/app/src/main/kotlin/agency/android/app/talk/voice/VoiceCapture.kt`.

| Model step | Production boundary |
| --- | --- |
| `Press` | `press` checks enabled, the target language's chosen mode and consent, availability, permission and visible target; `start` creates exactly the selected recognizer. |
| `Change` / `Revoke` | The caller changes a target/gate; `valid` rejects callbacks immediately and `reconcile` stops the resource. |
| `Result` | `TextRecognitionListener` checks the capture token and gate before `receive`; partial text stays separate. |
| `Stop` / `Close` | `retire` invalidates before platform cleanup; `close` also permanently prevents another start. |
| `Release` | `VoiceSession.close`; the Android adapter calls cancel and destroys in a finally block. |
| `Commit` | After cleanup, `receive` rechecks the target and retirement marker before handing final text to the editor. |

Bounds: two distinct capture tokens, one original and one changed target lease,
two languages, independent mode choices and consent for each language, independent
local/service availability, every initial enabled/permission/visibility combination,
and permission revocation. Target leases abstract home, account,
admission session, conversation, draft revision, cursor and language. Changes to
these never reuse a lease: typing the same words again is still a newer edit.
Other gate changes use the same invalidation path, checked individually by JVM
criteria. Partial/final text is abstracted to its kind; text insertion is tested
by `SpokenEditTest`. No liveness/fairness assumption requires a service to answer.

Invariants hold that creation is gated, the selected mode is preserved, callbacks
belong to the current capture, only current final text can reach the editor,
each capture contributes at most once, and at most one recognizer is owned.
Thirteen deliberate breaks pin these invariants, including borrowing the other
language's consent, selecting from availability, ignoring availability, an old capture callback,
a pending final result after explicit Stop, and delivery before resource release.

The model exposes cleanup and final delivery as separate steps to explore a
callback or invalidation during cleanup. Production calls and gate changes must
be serialized on the UI dispatcher. Platform creation is synchronous; JVM tests
also change the gate during creation and require cleanup without starting.
The factory owns resources until it returns them. A release attempt invalidates
callbacks even if Android throws, but neither the model nor JVM tests prove that
a failing recognition service physically stopped its microphone.

The caller supplies truthful persisted per-language choices, platform capabilities,
permission and current-session information. `press` resolves the target language's
choice itself; a single precomputed consent boolean cannot authorize it.
This slice does not yet connect a microphone button, permission launcher,
settings store or the composer. The caller must call `stop` before Send,
backgrounding, navigation or disconnect, and `close` at disposal. Host wiring
must test each of these events; the controller tests alone do not prove that a
screen invokes them. Discovery reports both capabilities without selecting either and makes no recognizer;
a chosen local mode that is unavailable cannot start, and local creation never falls
back to a generic service. The manifest declares `RECORD_AUDIO` and service
visibility, but no app entry point starts this controller yet.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-voice --module VoiceCapture
```
