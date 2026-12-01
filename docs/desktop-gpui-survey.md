# GPUI desktop survey

Checked on 2026-12-01 for the Windows and Linux desktop client.
This is a dependency and screen-coverage survey, not a claim that either platform has been built or tested.
The release-wait recommendation below records the survey's original decision.
For production, the [current dependency policy](desktop-components.md#build-on-the-existing-controls) permits an exact official Zed Git revision; its evidence requirements replace this survey's release gate.

## Recommendation

Use `gpui-component` as the candidate source of standard controls, and extract Agency's reusable compositions above it.
Keep the dependency choice conditional until a published component release works with the next official GPUI release.
The current component release uses a separately published GPUI snapshot, so installing it from crates.io does not satisfy the requirement to build on an official GPUI API.

Write the component-library design now; start GPUI-dependent implementation only after the release condition is met and the notes have been reviewed.
Rebuilding text editing, focus handling and table virtualization would create a second toolkit to maintain before Agency has demonstrated a need for one.

## Official GPUI: extraction and releases

The new [GPUI repository](https://github.com/zed-industries/gpui/tree/8d31300b294f6acc0c5809888bd2ff29e0bb7648) contains only a README at the checked commit, dated 2026-11-23.
Its [README](https://github.com/zed-industries/gpui/blob/8d31300b294f6acc0c5809888bd2ff29e0bb7648/README.md) says "See you in a few weeks."
The [release list](https://github.com/zed-industries/gpui/releases) is empty at the time of this survey.
The repository is an announced destination, not yet a source distribution that an application can use.

The [official crate registry](https://crates.io/api/v1/crates/gpui) still reports `gpui` **0.2.2**, published on **2025-10-22**, as the newest non-yanked release.
Its repository metadata points to `zed-industries/zed`, and its licence is Apache-2.0.
The [versioned package documentation](https://docs.rs/crate/gpui/0.2.2) describes a pre-1.0 framework with breaking changes between versions.
The [GPUI site](https://gpui.rs/) still directs contributors and documentation readers to the editor repository.

Neither the new repository's README nor the registry gives a version number or a calendar date for the next official release.
The survey therefore records the next release as **not published; date and version unconfirmed**.
An editor release, a new repository, and an official `gpui` crate release are separate events.
Recheck these sources when selecting dependencies; the date above is part of the conclusion.

`gpui` 0.2.2 is an official published API and could be evaluated on its own.
It is not evidence that the current community components compile with it.
An isolated prototype on 0.2.2 would require a separate compatibility assessment and could need replacement after extraction; waiting avoids that duplicate integration work.
This survey recommends waiting for the forthcoming official release rather than selecting that older baseline.

## What the community library provides

The project previously addressed as `longbridge/gpui-component` now resides in [GPUI Kit](https://github.com/longbridge/gpui-kit/tree/7fa360ad951364126c9d76b4842e2765b054c19f).
The published [`gpui-component` 0.12.0](https://crates.io/crates/gpui-component/0.12.0), released on 2026-11-30, is its styled component library.
[`gpui-base`](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/docs/ARCHITECTURE.md) already supplies shared interaction behavior and unstyled controls; `gpui-kit` is the application-facing facade.
The project's [release README](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/README.md) describes themes, layout, virtual lists, data tables, accessibility and UI test facilities.
These are upstream capabilities to evaluate, not results measured by this survey.

The [tagged workspace manifest](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/Cargo.toml) resolves its dependency named `gpui` to the package **`gpui-pre =0.3.15`**.
The [published component dependency metadata](https://crates.io/api/v1/crates/gpui-component/0.12.0/dependencies) confirms the snapshot dependency, and the [component manifest](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/crates/component/Cargo.toml) enables it by default.
The alternative GPUI Fast backend is a separate fork.
Neither choice is the official `gpui` release required for Agency.
Turning off defaults or adding an alias does not establish compatibility with official GPUI; it would need a supported release and a checked dependency graph.

The following coverage is read from the 0.12.0 tag, so it must be checked again against whichever official-compatible version is selected.

| Agency need | Existing building block | Work Agency still owns |
|---|---|---|
| Search and comment entry | [Input](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/input.md) for a single line; [Textarea](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/textarea.md) for wrapping, growing multiline text | Query behavior, draft lifetime, limits at the input boundary, and shortcuts that do not submit while an IME is composing. Verify Japanese input on both platforms. |
| Long request lists | [VirtualList](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/virtual-list.md) | Collapsible groups with counts, stable request identity, reply markers, matching excerpts, filter conditions and scroll preservation. |
| Work and usage tables | [DataTable](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/data-table.md) with virtualization, sorting, selection and column management | Columns and ordering appropriate to each screen, missing values and partial answers, and the node's meanings for numbers. |
| Explanation comparison tables | [Table](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/table.md), a simpler composable table | The bounded comparison layout, the first column's row labels, and attribution of the author's recommended column. A sortable data grid is unnecessary here. |
| App notices and failed reads | [Alert](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/alert.md) and [Notification](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/notification.md) | Durable inline failure with retry, explicit empty reasons, and separation between an app notice and an author's caution. |
| Loading and appearance | [Skeleton](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/skeleton.md) and [themes](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/component/theme.md) | Skeletons shaped like the actual rows, placeholders only for changing values, and the approved light/dark layouts. Unknown data must never become a displayed zero or empty result. |
| Keyboard and assistive technology | [Accessibility roles, actions and UI tests](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/docs/accessibility.md) | Names for composed controls, focus order, selection announcements and screen-reader checks on Windows and Linux. Passing a headless semantic-tree test does not prove those platform interactions. |
| Desktop notices outside the app | [SystemNotification integration](https://github.com/longbridge/gpui-kit/blob/7fa360ad951364126c9d76b4842e2765b054c19f/website/docs/system-notification.md) | App identity, permissions, privacy, activation and durable state. The documented Linux adapter needs session D-Bus and a notification daemon, and does not replace or retract notices by tag. |

The last row is an OS presentation service, not Agency's delivery mechanism for notices.
The node's existing APNs and Web Push routes do not by themselves provide a native Windows or Linux subscription.
That integration needs its own Client API design and is outside the inbox-list prototype.

## Explanation parts need a dedicated composition

Agency's [rich-request contract](protocol.md#rich-requests) defines a summary, background and seven part types: `text`, `delta`, `table`, `bars`, `checklist`, `caution` and `source`.
The [writing guide](decision-explanations.md) explains how they form the first post of a request.
Standard labels, tables and layout primitives can draw them, but the component catalog does not implement Agency's meaning or trust boundary.

The reusable pieces are candidates for a small reading and comparison library:

- Background sections that omit an empty member together with its heading.
- Changes of numbers whose supplied `from` and `to` remain display text, with neutral presentation when the effect is unknown.
- Bounded comparison tables and bar rows with readable values and units.
- Read-only checklists, author-attributed cautions and source text.
- A wrapping layout that keeps part order and places suitable adjacent parts side by side at wider widths.

The app must draw explanation content as the author's plain text inside the post.
It must not render HTML or Markdown, detect links, open a source, or turn an author's words into an app alert or an interactive control.
A table's recommended column must not change the recommendation on decision controls.
Unknown part types are omitted; an absent or unusable explanation falls back to `context`.
These requirements come from the existing contract and need focused tests when implemented.

The published GPUI and GPUI Kit packages report Apache-2.0 licences.
Agency's new original library code is to use **MIT OR Apache-2.0**, as the workspace does.
Depending on upstream controls does not make their code dual-licensed; preserve the terms and notices of any upstream material used.
The design note must distinguish original compositions from upstream dependencies and assets.

## Inbox prototype boundary

Use the approved inbox behavior and the current [glossary](glossary.md#requests-and-decisions).
The first prototype is a list driven by fictional fixtures, with no sign-in, keys, node process or network connection.
It should demonstrate:

1. The three groups, with collapsible headings and visible counts: Needs a decision, Questions and Needs a signature.
2. Search over the title, text, org/team, author and posts; a matching excerpt for a post match; collapsed groups revealed while searching.
3. Multiple org/team and author filters, removable conditions, a clear-all action and the result count.
4. Distinct loading, empty, filtered-empty and failed states, with a reason and an appropriate clear or retry action.
5. Long lists, long titles, post counts and a new-reply marker cleared when an item is opened.
6. A fixed list heading and controls, independent list scrolling, and selection retained by identity across filtering and refreshes.
7. Light and dark appearance at narrow, wide (from 720 logical pixels) and very wide (from 1,400) widths; the wider layouts reserve the detail and decision regions described by the approved design.

The detail screen, signing and sending are later work.
Their layout still constrains the list: the decision box precedes the posts; newer posts come first; a persistent action area remains reachable while reading; very wide layouts place the decision box in the right column.
Recent decisions and failed-send actions must eventually follow the glossary's kept-decision rules, with no progress tray or sending state added to the inbox.

For eventual node integration, the [Client API](protocol.md#client-api) supplies `mine`, `waitingOnViewer`, `source` and `answerWith`; the app must not derive authority or a signing target from labels.
Loading and failed team reads remain visible even when other teams have answered.
Unknown answer values follow the [compatibility policy](compatibility.md#node-and-apps-the-client-api-clientapi).
Native Windows and Linux identifiers, sign-in, key custody and notice delivery are separate integration questions; the current documented client-version header names only `ios`, `macos` and `android`.
The prototype should not invent extensions to these contracts.

## Boundaries before native node integration

These three boundaries apply to the later native client, without expanding the fixture-driven list prototype:

1. **Platform and API versions.** `x-agency-client` recognizes only `ios`, `macos` and `android`. An unknown platform is ignored rather than refused: its calls can be served, but its version is not counted in `agency status`. Adding Windows or Linux requires a protocol change for both this header and the `oldestApp` discovery floor, which uses the same [platform type](../crates/agency-proto/src/client_version.rs). When the app adopts a Client API version introduced by a breaking change, it must also send `x-agency-client-api` as the [compatibility policy](compatibility.md#node-and-apps-the-client-api-clientapi) specifies.
2. **Device-key custody.** The client holds its signing key; the node does not sign for it. The [custody values](protocol.md#key-custody-devicecustody) are `hardware`, `browser` (a non-extractable WebCrypto key) and `file`. A TPM or platform keystore qualifies as `hardware` only when the key really is hardware-held and non-extractable; a software keystore needs its own policy rather than being labeled hardware. This affects available actions: messages to a team's agents require `hardware` by default under `talk.custody`, and a `file` key is never accepted for them.
3. **Decision-box behavior.** Under [rich requests](protocol.md#rich-requests), an `answer` with text and no `choice`, on a request with options, is a comment: it enters the thread, does not decide or close the request, and gives the turn to the team. If an explanation changes while the owner is deciding, the client shows that change before signing, because the signature covers the decision envelope, not the explanation the owner read.

## Evidence needed before implementation and release

Before selecting the library dependency, check that the official GPUI crate is published, not yanked, and traceable to its source and licence.
Then verify that the selected published component release resolves to that official crate family without a Git dependency, local patch or substituted snapshot backend.
Record the selected versions and lockfile in the prototype change.

Build and test the prototype in Linux and Windows CI.
The Linux runner supplies the development libraries and display environment the selected release requires; the Windows runner builds for its native target.
Use the same dependency lockfile on both and retain build output and screenshots as review evidence.
Do not count compilation as proof of IME behavior, keyboard navigation, rendering or screen-reader support: test those interactions separately on each platform.

Behavior tests must observe the rendered list or the state that controls it.
For example, removing the query predicate must break the search test; removing one filter predicate must break a combined-filter test; treating a failed read as an empty success must break the state test; removing reply-marker clearing must break the open-item test.
Run and report those mutants with the prototype.
This survey changes no executable behavior, so no mutation test or GPUI build has been run for it.

The next deliverable is the component-library design: its name, extraction boundary, licence and dependency decision, including what happens if the community library has not yet adopted the official GPUI release.
