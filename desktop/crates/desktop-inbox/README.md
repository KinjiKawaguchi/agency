# Production inbox state

This unpublished crate maps complete `desktop-client` answers to app-owned inbox rows and immutable state transitions. It depends on no GPUI or prototype code. The app shell and reusable controls can consume it without learning Client API paths or deciding who may answer a request.

## Identity and mapping

Keys include the canonical home-node origin, account id, org id, team id and request id. Authors use a participant's runtime name scoped to that team. Display labels can change without changing filters, selection or acknowledgement. Root changes have a separate identity, no team and no author: their `member` is the subject of the change, and their `label` can be a device label. They appear in the signature group and are never requests to decide. Unknown request kinds appear in the decision group, retaining the original kind and answer target without granting any permission.

`from_snapshot` and `finish_refresh` require a root-title function from the shell. It receives the full `RootChange` (`kind`, `member`, `label`, `device` and fallback `what`); it must word known kinds in the screen's language using the shared words and use `what` only for an unknown kind. The adapter supplies no English default. `Row::title()` returns that worded text, which is also searched. On a language change, call `with_root_titles` with the new wording: it rewords retained data and reconciles selection without a network read. Finish any pending read with the current language's function.

The adapter uses the client's `mine` and `waiting` filtering, and preserves the complete source snapshot for actual waiting counts and replica provenance. A failed or partial read never becomes an empty successful answer. Root changes must name an org in the snapshot and have unique scoped identities. Guests inherit the client's owner-data suppression.

## Refresh and account changes

Construct `Inbox` for the selected `AccountKey`. `begin_refresh` returns a new state and an opaque `Refresh`; capture that handle with the selected account's transport, run `ReadClient::inbox` off the UI thread, and pass its result to `finish_refresh` on the current inbox state, not on a state captured before the read. Only the current attempt can complete, and only once. An answer naming a different account fails. The handle prevents late completion, but does not authenticate which transport supplied an answer: the shell must keep transport and handle together.

`ReadStatus` distinguishes not started, loading, ready and failed. `data()` and `visible()` return `None` until a complete answer exists. During a refresh or failure they keep the last answer, alongside the current status. A shell must show that status and the snapshot's replica metadata; retained data does not assert freshness. Compatibility and admission errors remain typed errors for the shell to handle before offering further operations.

Call `switch_account` on every account or admission change, including signing out and back into the same account. It drops data, conditions, selection and acknowledgement. A completion from before the switch cannot apply, even after switching back. This is in-memory state, with no credential store, sign-in flow, network scheduler or persistence.

## List behavior

Scope and author filters use stable keys: alternatives within each set, intersections between sets, query and optional group. Conditions can be toggled individually or cleared. Search includes the title, context, document, options, org/team ids and labels, author identity and label, and every post. Queries are literal, case-insensitive and bounded to 160 Unicode characters. Highlight ranges refer to the original UTF-8 text; excerpts prefer the newest matching post. Text remains plain data; the renderer must make untrusted text printable and must not interpret it as HTML or app instructions.

Search temporarily expands collapsed groups without changing their remembered state. Counts include collapsed rows and stay unknown until the first complete read. Filtering or a successful refresh clears a selection that is no longer visible, so clearing a condition does not silently reopen it.

Opening acknowledges only the selected scoped item's current reply content. A reply's identity includes its author, `by`, time, text and choice; a replacement with the same timestamp and count still becomes new. Unacknowledged occurrences supply the actual new-reply count: removing or reordering presented posts creates no new reply, and an identical appended post still counts. The account's own posts (`by == account.id`, never `from == viewer`) do not create reply markers. Keeping a detail selected does not acknowledge newly arrived content: the shell must call `open` when that revision has actually been presented. Acknowledgement survives temporary disappearance of a request in the same account, but is cleared on an account/admission switch. It lasts only for the in-memory inbox lifetime.

An opened request's structured explanation (protocol.md, "Rich requests") is read as the web's explanation model reads it (`web/src/desk/inbox/explanation/model.ts`), from the node's answer as untrusted data: summary, background and parts in the order given. A part of a type the app does not know, or with nothing to draw, is left out, so one part never takes the request down; an explanation with nothing to draw is none, and the screen keeps `context`. A table keeps only rows as wide as its columns, and its recommended column counts from 1. A bar's number is written from the integer's digits (at most 3 decimals) and its fill is bounded to a whole bar. A mock is told in its words, since the app draws no HTML; one without HTML to show, or with more than the node's 60,000 UTF-16 units, is a text. The background's texts, a term's meaning and a mock's words keep their lines (the client's text keys); titles, labels, cells and checklist items are one line. `wide_flags` says which parts take the whole width.

## Verification

Hosted Linux and Windows CI run all workspace tests and `ci/inbox_mutants.py`. Tests decode the shared `testdata/client` answers through the real read client and derive fictional multi-team, renamed-label, reply and failure cases from them. There is no network access. Mutants remove refresh fencing, single completion, failure retention, account matching/reset, root identity uniqueness, reply acknowledgement/content, own-post exclusion, filtering, literal/Unicode search, newest-post selection, query bounds and temporary expansion. Every mutant must fail its named test assertion; compilation failure is insufficient.

This is the state and mapping slice. The production shell, translated compatibility notice and reusable GPUI compositions are separate integration work; the disposable prototype remains unchanged.
