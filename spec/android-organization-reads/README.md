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
| `Renew` | `install` or `restore` replaces the node delegate and publishes a fresh `organizationSession` |
| `Close` | `CredentialLifecycle.forget` or a replacing `begin` invalidates the lease |

`CurrentAtDispatch` and `CurrentAtCompletion` require a live lease and the same
delegate. `ReplacementSurvives` requires an old failure to preserve replacement
admission. `PublishedSessionTracksRenewal` requires the published read-session
generation to advance atomically with every installed delegate. Six deliberate
model changes must produce counterexamples. JVM criteria separately test the production guards, account/guest checks, typed
sign-in failures, ordinary failures and cached-reader replacement.

Assumptions: a lease/delegate check has an atomic acceptance point; delegate
objects identify distinct admission generations. Dispatch means the local
check immediately before invoking the reader, not the socket write. An
in-flight request cannot be recalled. Disconnect after the acceptance point
does not retroactively retract a result; the UI must still dispose its keyed
session when navigation or admission changes. Account metadata comes from the
validated node reader. The model does not prove transport, signatures, stored
credential encryption, UI scheduling or eventual reauthentication. Compose tests
separately replace a delegate under the same lease and stable home handle: the host collects
`organizationSession`, keys `OrganizationTreeRoute` by that value, discovers the
new reader and ignores late results or denials from the old route. A failed
credential installation does not publish a generation.

```sh
python3 -I scripts/ci/check_tla.py   # every model of MODELS, this one included
```

The operation is nondeterministically a chart, agent-state, activity, tickets,
project-progress, team-budget, units'-budget, org-funding or org-numbers read. All nine kinds use the same before/after boundary; the model checks every kind
under the same interleavings. `OrganizationReadBoundary.admitted`, the one helper of every read of a unit page, maps `Dispatch`,
`Complete` and `FailSignIn` to `OrganizationReadBoundary.read`, just as
`AdmittedOrganizations.chart` does. `AdmittedUnitStatesTest` breaks the production
boundary for both unit resources and checks delegate replacement, disconnect and
sign-in expiry. The model still does not prove the UI's polling or pagination.

`AdmittedUnitTasks.read` applies the same boundary to the owner-only tickets
read. `AdmittedUnitTasksTest` checks same-lease delegate replacement, disconnect
during the read and sign-in expiry without expiring a replacement. The model
does not decide which orgs or teams a viewer may read; client criteria pin the
owner, capability, org and refusal gates separately.

`AdmittedProjectProgress.read` applies the same boundary to the owner-only
project-progress read, and `AdmittedProjectProgressTest` checks it the same three
ways. `ProjectProgressClientTest` pins its owner, capability, org and refusal gates.

`AdmittedBudgets` applies the same boundary to the team-budget and units'-budget
reads, and `AdmittedBudgetsTest` checks both the same three ways.
`BudgetClientTest` pins their member, capability, org and per-route refusal gates.

`AdmittedFunding` applies the same boundary to the owner's org-funding read, and
`AdmittedBudgetsTest` checks it the same three ways. `FundingClientTest` pins its
member, capability, org and refusal gates.

`UnitPageReads.admitted` (AdmittedUnitPage.kt) puts every read of `UnitPageReads`, the carrier of a unit page's reads, under that helper in one place;
`AdmittedUnitPageTest` reads the carrier's fields, so a read added to it that is not wrapped fails, and asks every read
through the delegate replacement, the sign-in expiry and the source it must reach.

`AdmittedOutcomes` applies the same boundary to the owner's org-numbers read
(`GET /api/orgs/<org>/outcomes`), and `AdmittedOutcomesTest` checks it the same
three ways, with the node's refusal of the numbers as the read's own answer that
expires nothing. `OutcomesClientTest` pins its member, org, days and refusal gates:
no capability is asked for, since the node answers 403 to anyone but the owner.
