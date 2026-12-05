# Android message drafts

`MessageDrafts.tla` maps the atomic operations of `FileMessageDraftStore` to a
bounded lifecycle model. The process-wide monitor serializes each file operation;
a ticket can remain outstanding while another edit or disconnect takes place.

The checked bounds are two homes, two account/conversation keys per home, two
writes per key per generation, and one retirement per home. Text has three
values: empty, nonempty and unreadable. One outstanding ticket plus arbitrary
fresh edits models a
late completion competing with other writers. Crash loses the outstanding ticket
but leaves the durable home marker and conversation files. A retirement
changes which generation of files is visible before deleting the old ones.
An unreadable read issues a recovery ticket; an explicit edit may replace the
record only while it remains unreadable in that home generation. A successful
empty write retains a revision.

Properties:
- `FreshOnly`: normal writes use the current generation and revision; recovery
  uses the current generation and an unreadable record, never a repaired one.
- `EveryWriteAdvances`: every accepted write, including a clear, advances revision.
- `RetirementAdvances`: retiring a home invalidates its outstanding tickets.
- `OnlyTheTargetChanges`: writes and retirements preserve unrelated drafts.

`breaks.json` removes each deciding rule and requires TLC to find a violation.
JVM mutants separately remove the corresponding generation/revision checks,
revision replacement and scope checks in the production store.

UUIDs are assumed unique, represented by monotonic integers. Atomic rename and
successful file/directory synchronization are assumed; JVM tests cover failed
file synchronization, parsing, size bounds, abandoned temporary files and
reopening. The model does not prove filesystem behavior after a power failure,
multiple app processes, cryptography, delivery, host wiring or eventual progress.
The generated UTF-16 round-trip test covers draft encoding separately; drafts
can contain text that the signing boundary refuses.

Run through the project's heavy-command gate:

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-drafts --module MessageDrafts
```

The `tla-model` workflow runs this model and its deliberate breaks. Changes to
this model, its checker, or the mapped production store select the proof checks.
