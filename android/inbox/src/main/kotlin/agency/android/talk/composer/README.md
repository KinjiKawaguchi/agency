# Message field and final speech

`SpokenText` owns a field's text, selection and IME composition for typing and
final speech alike; `SpokenField` is how speech sees it. `MessageEditor` is the
message field's `SpokenText`, whose place is the conversation's scope and session.
A request's answer field in the inbox is another, whose place is the request.

`MessageEditor` owns the field's text selection and IME composition. The host
owns `MessageComposition` and draft persistence. `MessageComposer` uses this
editor for both keyboard edits and final speech, rather than keeping a second
cursor in a voice adapter. A host can supply the editor through `fieldEditor`.

A speech lease identifies one editor and its current revision. Changing text,
selection or IME composition invalidates it, including changing back to the same
value. A changed host draft revision, home, account, conversation or session also
invalidates it. Each insertion checks the current host state before accepting a
result, including a restoration that has not reached the next frame yet. A lease
is unavailable during IME composition. Recognition remains responsible for its
own permission, consent, language, visibility and lifecycle gates.

Accepted final text uses `spokenInto` and consumes the lease before calling the
draft owner. Empty results do not write. Cursor-only changes do not persist a
draft; changed text calls the supplied edit function once. The function cannot
sign or send. An acknowledgement from the draft owner keeps the field's cursor;
an external replacement puts it at the end of the replacement. All calls and the
host's edit acknowledgement must be synchronous on the UI dispatcher. The caller
must supply the actual current composition, not the snapshot from recognition's
start.

`MessageEditorTest` checks stale and cross-editor results, scope changes before
rendering, selection and IME changes, reentrant delivery, and 160 generated
insertions across both languages and Unicode text. `MessageEditorComposerTest`
drives the real Compose field and verifies that final speech never presses Send.
These tests cover the editor boundary, not Android service behavior or the
future microphone entry's calls to stop on Send, backgrounding or navigation.
