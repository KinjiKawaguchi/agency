# Voice in a field

`VoiceInput` joins the recognition controller to one `SpokenField`: the current
conversation's `MessageEditor`, or the `SpokenText` of a request's answer in the
inbox (`rememberFieldVoice`, provided to the inbox through `LocalFieldVoice`). Both
use the same recognizer, settings sheet, button and words. It acquires the cursor
lease before an explicit press. Partial words remain in capture state; only final
words may insert into the draft. Insertion never signs or sends. Place (scope and
session, or request), revision, selection, IME, language, mode, permission and
visibility changes invalidate the result. The inbox's decide and comment buttons
stop the voice before they hand the answer to the host.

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
language, per-language mode and consent choices, and each consent's service
package, never audio or text. Unbound records cannot authorize any service.

The host reads the default recognition component from Android and displays its
application label through the printable-label filter, capped at 80 Unicode
scalars. A missing label is omitted. Agree names the displayed package and checks
it is still current. Every gate reads the current package; a change stops capture
and requires agreement for that app. Creation pins the current component explicitly
and checks its package against the gate, so a default change cannot redirect audio
to an app the person did not agree to use.

The fixed failure notice leaves typing and Send available. Missing service or local
capability is quiet settings text. No-match and cancellation stay quiet; final text
can be read and edited before sending. The selected mode never changes because a
service is missing. The app ignores audio buffers without examining or retaining them.

The bounded model is [VoiceCapture](../../../../../../../../../../spec/android-voice/README.md).
It separates invalidation, cleanup and final delivery/Send, with two capture tokens,
two languages and modes, independent consent/capability bits and one Send. Physical
microphone behaviour and OS event delivery remain platform assumptions.
