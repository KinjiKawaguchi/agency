# Voice in the current conversation

`VoiceInput` joins the recognition controller to the current `MessageComposition`
and its one `MessageEditor`. It acquires the cursor lease before an explicit
press. Partial words remain in capture state; only final words may insert into
the draft. Insertion never signs or sends. Scope, session, revision, selection,
IME, language, mode, permission and visibility changes invalidate the result.

`VoiceLifetime` observes pause/stop, admitted-host close and composition disposal.
The host also subscribes to navigation and window focus, so leaving and returning
before a render cannot revive listening. Stop invalidates the saved editor lease
before recognizer cleanup; settings changes persist only afterwards. Both the
button and keyboard Send paths stop before the signing callback.

The permission launcher is separate from language-specific service consent. Its
result records permission refusal, never starts recognition. Off, missing consent
or an unavailable chosen mode opens the reusable voice-only settings sheet. Only
an explicit subsequent microphone press may start. The app supplies one
`VoicePreferences` from a private no-backup directory; its record contains enabled,
language, per-language mode and consent choices, never audio or text.

The fixed failure notice leaves typing and Send available. Missing service or local
capability is quiet settings text. No-match and cancellation stay quiet; final text
can be read and edited before sending. The selected mode never changes because a
service is missing. The app ignores audio buffers without examining or retaining them.

The bounded model is [VoiceCapture](../../../../../../../../../../spec/android-voice/README.md).
It separates invalidation, cleanup and final delivery/Send, with two capture tokens,
two languages and modes, independent consent/capability bits and one Send. Physical
microphone behaviour and OS event delivery remain platform assumptions.
