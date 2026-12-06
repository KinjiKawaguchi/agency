# Admitted organization reads

`OrganizationReads.tla` checks one organization operation, one credential lease,
and at most two successive node delegates (one renewal). Discovery, metadata
access and chart reads use the same before/after boundary. Renewal, expiry and
disconnect can interleave with an operation. This is a safety proof, not a
progress or network-delivery proof.

| Model action | Production boundary |
| --- | --- |
| `Resolve` | `AdmittedHomeNode.organizations` selects the current delegate |
| `Dispatch` | `organizationCall` checks `requireDelegate` before calling the reader |
| `Complete` | `organizationCall` checks `requireDelegate` after the reader returns |
| `FailSignIn` | `expire` removes admission only for that same current delegate |
| `Renew` | `install` or `restore` replaces the node delegate |
| `Close` | `CredentialLifecycle.forget` or a replacing `begin` invalidates the lease |

`CurrentAtDispatch` and `CurrentAtCompletion` require a live lease and the same
delegate. `ReplacementSurvives` requires an old failure to preserve replacement
admission. Five deliberate model changes must produce counterexamples. JVM
criteria separately test the production guards, account/guest checks, typed
sign-in failures, ordinary failures and cached-reader replacement.

Assumptions: a lease/delegate check has an atomic acceptance point; delegate
objects identify distinct admission generations. Dispatch means the local
check immediately before invoking the reader, not the socket write. An
in-flight request cannot be recalled. Disconnect after the acceptance point
does not retroactively retract a result; the UI must still dispose its keyed
session when navigation or admission changes. Account metadata comes from the
validated node reader. The model does not prove transport, signatures, stored
credential encryption, UI lifecycle handling or eventual reauthentication.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-organization-reads --module OrganizationReads
```
