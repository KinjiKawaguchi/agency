# Reusable desktop components

Design proposal for the Windows and Linux GPUI client, dated 2026-12-01.
The [GPUI survey](https://github.com/KinjiKawaguchi/agency/blob/b68d29d5accd596bab29dcd918c88b74cbf4edfd/docs/desktop-gpui-survey.md) records the release evidence and screen requirements behind this proposal.
This note chooses a boundary and an adoption policy; exact dependency pins belong to the production workspace change.

## Name, purpose and licence

Use **`gpui-decision-kit`** as the proposed crate name: reusable components for reading, comparing and choosing in a desktop application.
The name is a candidate, not reserved; check registry availability before publishing.

Original code will be licensed **MIT OR Apache-2.0**, matching Agency.
The crate will include both licence texts, a README, API documentation and a small example with fictional data.
It must be usable without Agency, an account, a node, credentials or a service connection.

Keep upstream code and assets under their own licences and retain their notices.
The surveyed GPUI and GPUI Kit packages are Apache-2.0; using them does not relicense them.
Use their public APIs instead of copying their control implementations.
The initial library needs no bundled font or icon set of its own.

## Build on the existing controls

Production uses **GPUI from the official `zed-industries/zed` Git repository**, pinned by a full `rev`; it does not wait for another crates.io release.
Use a `gpui-component` commit compatible with that exact Zed revision where available, or build directly on GPUI for the initial slice.
Use its input, textarea, table, list, button, overlay, skeleton and theme facilities where they fit the approved design.
The library adds compositions and presentation constraints that the application needs, rather than a parallel set of basic controls.

This is conditional: the surveyed 0.12.0 release uses `gpui-pre =0.3.15`, so it is not an eligible dependency today.
The [tagged upstream manifest](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/Cargo.toml) is the evidence, not the Rust import name `gpui`.
Record both exact pins, their compatibility evidence and the upgrade procedure in the desktop README.
Do not substitute a fork or snapshot package such as `gpui-ce`, `gpui-pre`, `xgpui` or `gpui-box`.
If no component commit resolves to the same official Zed commit, omit it and record the additional control work; do not patch an incompatible component release into apparent compatibility.

| Approach | Benefit | Cost and decision |
|---|---|---|
| Compose `gpui-component` | Reuses standard interactions, themes and testing facilities | Preferred when it resolves to the same official Zed commit. Some presentation must fit its extension points. |
| Compose `gpui-base` directly | Reuses behavior while owning more of the visual structure | Consider only for a measured layout mismatch and the same official dependency graph. It adds presentation maintenance. |
| Build directly on GPUI | Can proceed without a compatible community commit | Requires Agency to maintain text editing, focus, accessibility and other control behavior. Keep that work in small reviewed app slices. |

An extension point that already exists upstream is cheaper to maintain than a copied control.
If one is missing, first demonstrate the mismatch with a focused example and propose that extension upstream.
Do not add a generic wrapper around every upstream type: that would make every upstream change an Agency library change without adding useful behavior.

## Dependency and ownership boundaries

```mermaid
flowchart TD
    A[Desktop feature] --> B[Reusable compositions]
    B --> C[Community controls]
    C --> D[Official GPUI]
    A --> E[Agency API adapter]
    E --> F[Agency protocol types]
```

The arrows are dependencies.
There is no dependency from the reusable library to the Agency adapter or protocol types.
The adapter converts checked answers to presentation inputs; the feature owns query state, selection and actions.
The survey's native-integration boundaries apply to the app: desktop platform identifiers and discovery floors need a protocol change, and a device's claimed custody must match its actual key storage.
The library does not choose or extend those contracts.

| Owner | Responsibilities |
|---|---|
| GPUI and community controls | Rendering, native input, focus mechanics, control semantics, virtualization and basic themes. |
| `gpui-decision-kit` | Grouped-list composition, filter conditions, explicit read-state presentation, and bounded reading/comparison components. |
| Desktop feature | Inbox groups and words, request identity, query matching, selected request, reply markers, navigation, confirmation preferences and decision behavior. |
| Agency API adapter | Answer decoding and validation, capabilities, compatibility, partial reads and conversion from protocol types. Sign-in, key custody and transport remain application concerns. |

Extracting the entire inbox would make a reusable library depend on the meanings of `mine`, `answerWith`, request kinds and kept decisions.
A wire change would then require a library release and unrelated applications to update.
Keeping that mapping in one adapter avoids this coupling.
If adding a wire field still requires edits across multiple generic components, inspect the adapter and component boundaries before adding per-screen fixes.
No existing application code needs refactoring for this documentation change; the boundary is to be checked during the prototype extraction.

## First extraction: the inbox list

Use a desktop Cargo workspace, with the initial library at `desktop/crates/gpui-decision-kit` and the application beside it, when implementation begins.
Give that workspace its own dependency lockfile and Linux/Windows CI jobs.
Making the node workspace's tests require GPUI's system libraries would couple unrelated build environments; the desktop workspace keeps that dependency with the clients that use it.
Keep related behavior, presentation and tests together by feature, such as `read_region`, `filter_bar` and `grouped_list`.
Agency's inbox model and API adapter remain in the desktop application, outside this crate.
Keep files focused and split them before a single file becomes a collection of unrelated components.

The first surface is deliberately small:

| Composition | Inputs and events | Excluded policy |
|---|---|---|
| Read region | Explicit loading, ready-empty, ready-content or failed presentation; labels, skeleton content and a retry event | Fetching, retry timers, authentication, and treating an absent answer as zero or an empty list. |
| Filter bar | Supplied query control and removable conditions with stable keys; remove-one and clear-all events | Org/team identifiers, query parsing, matching, persistence and the source of result counts. |
| Grouped list | Groups, labels, counts, item keys, row content, selected key and expansion state; select and expand/collapse events | Which requests belong to the viewer, what each request kind means, and whether an item may be decided. |

Use opaque keys supplied by the application, never row indices, titles or a parsed item reference.
The application replaces presentation snapshots when data or filters change.
Components report intent through callbacks and do not mutate application-owned collections or silently change selections.
Focus and scroll handles stay with the mounted view that owns them; a rerender must not recreate the text input's retained state.
Each independently scrolling region has its own scroll state.

The app decides what to do when filtering hides the selected request and when it reappears.
The library must not substitute the next row under the same index.
Search expansion is an app-supplied state so that clearing the query can restore the previous collapsed groups.

The current [Client API](protocol.md#client-api) gives the owner's clients only requests on the addressee's turn: `waiting` is absent or `"owner"`.
After the node takes an answer or comment, that request leaves the owner's list until the author replies and gives the turn back, if the request remains open.
The adapter treats this absence in a successful read as expected, and the feature handles the vanished selection by identity; neither turns it into a failed read or selects another item by its old row index.
Keeping requests on the team's turn visible would require an approved screen decision and a later node change; this design does not assume that behavior.

Loading affects only changing values; fixed words remain readable.
A read that fails is not a successful empty answer.
The caller provides the reason for an empty result and the action that clears its conditions.
For an inbox assembled from several teams, the app preserves each team's loading or failed state rather than allowing one successful team to imply a complete answer.

## Later extraction: explanation and reading components

The list prototype does not need the whole request-detail screen.
Add reading components when that screen first uses them, keeping each addition small enough to review with its example and tests.
Candidate components are background sections, number changes, comparison tables, bar rows, read-only checklists, attributed cautions and source text.
The application owns the post author, post order and explanation-to-component mapping.

Use small typed presentation inputs, built through constructors or builders, with readable accessors.
They are not serialized wire types and carry no Agency identifiers or signing fields.
Do not duplicate Agency's JSON schema or its limits in a second protocol implementation.
The API boundary validates the actual wire data against the existing contract; generic constructors independently reject malformed presentation input such as a ragged table, an out-of-range column or an invalid scale.
Exact GPUI-facing Rust signatures follow the selected and reviewed official Zed revision.

The [rich-request contract](protocol.md#rich-requests) remains the authority for the Agency adapter:

- Render summary, background and parts as plain text attributed to their author. Localized headings belong to the app; an empty section has no heading.
- Keep an author's caution inside the post. It uses a different composition from an app failure or notice, so author text cannot acquire app authority through a style switch.
- A source is text, with no opening action. Do not use a Markdown/HTML renderer, data detection or automatic links for explanation content.
- A comparison's recommended column is the author's claim. Only the options' `isRecommended` may influence the decision controls, which remain in the application.
- Number changes preserve their supplied display strings. An unknown effect is neutral. Bar values and their decimal scale are interpreted once at the adapter boundary and drawn with readable values, including all-zero data.
- Unknown part types are omitted. If the explanation is absent or unusable, the app shows `context`; one bad explanation must not hide the list or another request.
- A text-only `answer` with no `choice` on a request with options remains a comment: it does not decide or close the request and gives the turn to the team. The application owns this distinction.
- A changed explanation while deciding is an app event that must be shown before signing. The library neither signs nor decides whether a decision is valid.

Keep these mappings and fallbacks in the adapter's tests.
The reusable library tests presentation and interaction without needing an Agency node or protocol fixture.

## Theme, layout and accessibility

Use the selected controls' theme facilities and a small set of composition-level choices for spacing and density.
Colors, typography and focus appearance must remain consistent with the approved inbox, in light and dark modes.
The application owns the 720 and 1,400 logical-pixel transitions and its list, detail and decision columns; they are not universal constants of the library.
Compositions accept their available width and wrap without imposing an application shell.

The list's controls stay in view while the rows scroll.
Selection, expanded state, reply status and failure must be readable without color alone.
Composed controls need persistent accessible names, visible focus and the same action from a pointer, keyboard or assistive technology.
Never capture navigation or submit shortcuts while a text input is composing.
The app adapts platform shortcuts and owns which command they trigger.

System notifications remain outside the first library surface.
They need platform identity, activation, privacy and delivery policy that a generic visible notice does not have.
An OS notice must never be the only place an actionable failure survives.

## Validation and publishing

The prototype uses fictional data, and GPUI builds and tests run in Linux and Windows CI.
It does not reach a live node or read local credentials.
For production, verify the exact official Zed and compatible component pins, then use the same lockfile on both runners.
Keep CI setup separate from assumptions about development-machine privileges or installed system libraries.

| Behavior to establish | Evidence | Mutation that must fail |
|---|---|---|
| Search and combined filters show the intended requests | Interact with the list and assert visible item identities and matching excerpts | Remove the query predicate or one filter predicate. |
| Failed reads remain actionable | Drive loading, empty, filtered-empty and failure fixtures; assert the displayed reason and retry action | Map failure to ready-empty. |
| Opening an item acknowledges its reply | Open a marked request and assert the marker clears on that request only | Remove acknowledgement or key it by row index. |
| A comment changes which requests the node returns | Drive the selected request's disappearance after a comment and return after a reply; assert no failure and no substitution of another row | Treat the expected absence as a failed read or retain selection by row index. |
| Collapsing and search preserve group state | Collapse, search, clear the query and inspect headings and rows | Discard the saved expansion state on search. |
| Display components preserve the author/app boundary | Inspect rendered roles, text and available actions | Replace an author caution with an app alert, or enable opening source text. |
| Generic extraction is independent | Build the library example with no Agency dependency, key or network setup | This is a dependency check, not a behavior mutant. |

Only run a mutant once its behavior exists; this note reports no mutation tests as completed.
For the prototype, retain the exact checks, mutant outcomes and Linux/Windows build results in its PR.
Capture light/dark screenshots at the three widths, plus long lists and each read state.
CI compilation and headless component tests do not prove OS text input, rendering or assistive technology: record separate keyboard, Japanese IME and screen-reader observations on both platforms before production use.

Creating a separate public repository, publishing to a registry or reserving the candidate name requires the project owner's explicit approval.
The technical criteria below do not grant that approval.
With approval, publish the library only after its standalone example and tests pass against the same official GPUI family as the application, its package contains the licence files and needed assets, and its documentation states the tested versions and platforms.
Give it its own semver when published; a public API change follows that version independently of the node's release.
Do not publish a placeholder crate to reserve the name.

The production sequence starts with the [device-key design](desktop-signing.md), followed by the inbox list and its first three compositions.
Signing code requires protocol review of that design; read-only UI work can proceed while providers are qualified.
All desktop packages keep `publish = false`; Linux and Windows CI supply build and test evidence.
