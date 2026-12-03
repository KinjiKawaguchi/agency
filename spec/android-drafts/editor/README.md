# Draft editor ordering

`DraftEditor.tla` models `MessageDraftSession` while a read or write is suspended.
`Edit` maps to `edit` and `change`; `ReadDone` to `read(restore = true)`;
`StartSave`, `RetryRead`, `SaveDone`, `SaveFails` and `SaveStale` to the single
worker's `save`; `Sign` and `Kept` to `begin` and `complete`; `Close` to `close`.

One editor has at most three revisions, two possible typed values (empty and
nonempty), and one distinct initially stored value. Reads and writes may finish
between arbitrary edits. A failed opening read may be tried again on an edit.
A stale write ticket is terminal for that editor: it never obtains permission
again by rereading after another writer or a home retirement.

The invariants are:
- `EditsWin`: an opening read and a retained-message completion preserve newer
  edits, including an edit back to the empty string.
- `ClosedViewStays`: completion of an operation cannot change a closed editor.
- `OnlyCurrentSaveClearsFailure`: successful storage of an older revision cannot
  clear a warning while a newer revision is still unsaved.
- `StaleNeverReadsAgain`: a refused stale ticket never starts a new read.

Five deliberate breaks pin these rules. JVM tests mutate the corresponding
production guards, and separately check serialized IO, unreadable-value
replacement, no write on opening, retry on the next edit, persistence of a clear,
readiness independent of draft storage, and exact generated UTF-16 edits.

Assumptions: editor methods and the worker run on one dispatcher; revisions do
not overflow; the persistence port enforces the scope/generation/revision checks
proved by the adjacent `MessageDrafts` model. The editor model abstracts a
successful unreadable-value replacement as a successful write. Cancellation and
closing prevent view updates but do not promise that blocking file IO is
interrupted: disconnect must retire the home in the store as well. Keep each
editor session across navigation until its admitted connection ends, so pending
writes are not cancelled merely because the screen changed. No eventual IO,
message delivery, cryptography, or real app host wiring is proved here.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-drafts/editor --module DraftEditor
```
