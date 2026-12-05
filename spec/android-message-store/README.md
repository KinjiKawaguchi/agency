# Android signed-message retention

`MessageRetention.tla` models the atomic operations of `FileMessageStore` and
`MessageFiles`, under the process-wide monitor:

| Model | Code |
| --- | --- |
| `Read` | `read`: read the current home generation and account revision |
| `Commit(1)` | `write`: retain or update the account's signed messages |
| `Commit(0)` | `write` with no entries: retain an empty revision tombstone |
| `OtherCommit` | another writer's fresh read and compare-and-set write |
| `Retire` | `removeHome`: durably replace the home generation first |
| `Cleanup` | delete files whose generation is no longer current |
| `Reopen` | restart without losing durable generations or records |

The checked bounds are two homes, two accounts per home, two revisions per
generation and one retirement per home. An entire queue is opaque and either
empty or nonempty; the revision, rather than its contents, decides conflicts.
UUIDs are assumed collision-free and represented by increasing integers.

Properties:
- `FreshOnly`: a write uses the current generation and revision. A delayed
  completion cannot overwrite a discard or a newer message.
- `ClearAdvancesToo`: clearing the queue advances its revision too. An old empty
  snapshot cannot later restore an entry that was discarded.
- `OnlyTargetChanges`: an account write and a home retirement preserve other
  scopes.
- `RetirementInvalidates`: retirement advances the durable generation before
  record deletion, making old tickets unusable even across an interrupted cleanup.

The five deliberate breaks in `breaks.json` must produce counterexamples.
Production JVM mutants separately remove the mapped checks. Barrier-based JVM
checks cover the shared monitor. File-sync and directory-sync failures, bounded
parsing, actual signatures, scope checks and reopening are JVM tests, not TLA
proofs. The model assumes atomic durable replacement, a single app process and
exclusive access to its private directory. It proves no filesystem power-loss
semantics, signature algorithm, network delivery, automatic retry, host session
cancellation or liveness. The host must still cancel and join sending work before
retirement; an HTTP request already dispatched cannot be withdrawn.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-message-store --module MessageRetention
```

Run through the shared heavy-command gate. The `tla-model` workflow runs the
model and deliberate breaks when the store or this specification changes.
