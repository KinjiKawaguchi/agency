# Android voice capture

`VoiceCapture.tla` models the resource and callback lifetime in
`android/app/src/main/kotlin/agency/android/app/talk/voice/VoiceCapture.kt`.

| Model step | Production boundary |
| --- | --- |
| `Press` | `press` checks enabled, the target language's chosen mode and consent, availability, permission and visible target; `start` creates exactly the selected recognizer. |
| `Change` / `Revoke` | The caller changes a target/gate; `valid` rejects callbacks immediately and `reconcile` stops the resource. |
| `Result` | `TextRecognitionListener` checks the capture token and gate before `receive`; partial text stays separate. |
| `BeginSend` / `Submit` | `VoiceInput.submit` invalidates the editor lease, stops recognition and completes cleanup before invoking the signing callback. |
| `Stop` / `Close` | `retire` invalidates before platform cleanup; `close` also permanently prevents another start. |
| `Release` | `VoiceSession.close`; the Android adapter calls cancel and destroys in a finally block. |
| `Commit` | After cleanup, `receive` rechecks the target and retirement marker before handing final text to the editor. |

Bounds: two distinct capture tokens, one original and one changed target lease,
two languages, independent mode choices and consent for each language, independent
local/service availability, every initial enabled/permission/visibility combination,
one explicit Send split across invalidation, cleanup and the callback,
and permission revocation. Target leases abstract the field's place (home, account,
admission session and conversation for talk, the request for an inbox answer), draft revision, cursor, language and the current recognition-service package. Changes to
these never reuse a lease: typing the same words again is still a newer edit.
Other gate changes use the same invalidation path, checked individually by JVM
criteria. Partial/final text is abstracted to its kind; text insertion is tested
by `SpokenEditTest`. No liveness/fairness assumption requires a service to answer.

Invariants hold that creation is gated, the selected mode is preserved, callbacks
belong to the current capture, only current final text can reach the editor,
each capture contributes at most once, and at most one recognizer is owned.
Fourteen deliberate breaks pin these invariants, including borrowing the other
language's consent, selecting from availability, ignoring availability, an old capture callback,
a pending final result after explicit Stop, delivery before resource release, and signing before cleanup.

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
`VoiceInput` reads the current draft through its `SpokenField` (the shared `MessageEditor`,
or an inbox answer's `SpokenText`), so field changes reject callbacks before a render. `VoiceLifetime` stops synchronously on
pause/stop and closes on disposal or admitted-host close. Navigation and window
focus events stop before another frame, including a leave-and-return sequence.
The host calls the same `submit` wrapper for the button and keyboard shortcut.
The production settings store lives in the application no-backup directory;
changing enabled/language/mode stops before persistence. Permission answers never
start recognition: another explicit microphone press is required.

Discovery reports both capabilities without selecting either and makes no
recognizer; unavailable local mode never falls back to a generic service. JVM
criteria and actual host Compose tests pin these call sites. The model abstracts
Android lifecycle/permission events as gate changes or Stop/Close; it assumes
they are delivered on the UI dispatcher and does not model the OS scheduler.

```sh
python3 -I scripts/ci/check_tla.py   # every model of MODELS, this one included
```

Service consent is computed for the current package before entering this model's
per-language consent bits. `VoiceServiceConsentTest` exhausts both languages and
16 distinct package identities (512 pairs), including encode/decode reopening;
`VoiceServiceInputTest` covers a service change and an obsolete Agree action.
The factory pins the approved package's explicit component. Package changes are
gate changes, represented by the target lease abstraction above.
