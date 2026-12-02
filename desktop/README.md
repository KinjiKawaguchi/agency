# Inbox prototype and production dependency baseline

This is a **disposable prototype**, not a production desktop client or a published component library.
It evaluates the approved inbox list on Windows and Linux using fictional data only.
Delete the entire `desktop` directory and its dedicated CI workflow to discard it; no node crate, Client API or shared workspace depends on it.
Workspace packages have publication disabled. Creating a public repository, reserving a crate name or publishing requires the project owner's explicit approval.

The separate [`desktop-client` crate](crates/desktop-client/README.md) prepares the production Client API read boundary and startup compatibility check. The fictional executable does not use it yet.
The [`desktop-words` crate](crates/desktop-words/README.md) holds the inbox's English and Japanese words, generated from and checked against the web's. The fictional executable uses them; set `PROTOTYPE_LOCALE` to `en` (the default) or `ja`.

## Dependency boundary

This Cargo workspace is independent of the repository's node workspace and has its own lockfile.
Both UI dependencies use full Git revisions:

| Dependency | Official source | Revision |
|---|---|---|
| GPUI | [zed-industries/zed](https://github.com/zed-industries/zed/tree/69e2130295c2649963eb639fc70b4f2ee8ea1624/crates/gpui) | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| Components | [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit/tree/0f0ab35233212f8f3277028995caf0c41e13ee6c) (component 0.5.1) | `0f0ab35233212f8f3277028995caf0c41e13ee6c` |

The component commit requests registry GPUI 0.2.2. The workspace's `[patch.crates-io]` resolves that request to the same official Zed revision as the app; no upstream source is edited and no substitute backend is used.
The dependency guard requires exactly one resolved GPUI package at that revision, the pinned component source, and publication disabled for every workspace member.
It rejects `gpui-ce`, `gpui-pre`, `gpui-fast`, `xgpui` and `gpui-box`, including snapshot helper packages.

The GPUI commit is the source revision recorded by the official 0.2.2 crate, which makes it a conservative starting point for the controls already used here.
That crate's source metadata also records a dirty publishing tree, so the published archive does **not** prove Git compatibility: Linux and Windows builds and interaction tests must establish it.
The lockfile records the official source's transitive Git dependencies as well as registry dependencies.
The Linux constraint `libc =0.2.182` retains the `ENOATTR` alias used by the archive dependency (`zed-async-tar` through `xattr 0.2.3`).

Production may proceed on this official Git baseline under the [current dependency policy](../docs/desktop-components.md#build-on-the-existing-controls). The app's Client API reads, startup compatibility notice and production inbox are separate changes; this executable remains the disposable UI harness.
Signing adapters follow the reviewed [device-key design](../docs/desktop-signing.md) and still need provider qualification; read-only UI work can proceed.

### Upgrading the pins

1. Select a full commit from the official Zed repository and a component commit that builds against it. Change the two workspace dependencies and the identical GPUI patch together. If no component commit is compatible, omit it and review the replacement control work; do not use a substitute backend or edit upstream APIs to force a match.
2. Regenerate `Cargo.lock` in an isolated dependency-resolution environment and review every changed source. Commit it; both platform runners use `--locked`. Neither production nor component packages may enable publication.
3. Run the source guard and its refusal tests/mutants, then native build, all behavior/interaction tests, clippy and deciding-line mutants on GitHub Linux and Windows. Inspect the captured light/dark states and all widths before asking for review.
4. Record the new pins, reason, compatibility evidence and any migration work here. When an official extracted GPUI release becomes available, evaluate it through the same process instead of changing sources automatically. Native IME and assistive-technology qualification remains separate from CI.

The component library supplies retained text input, focus handling, list items, buttons and themes.
The app composes a read region, filter bar and grouped list in private modules; it does not create the proposed public library or promise to keep these APIs.
Original code uses MIT OR Apache-2.0; dependencies keep their own licences. No upstream source or assets are copied here.

## Behavior

- Three collapsible groups retain counts. Searching temporarily expands groups and restores their prior state when cleared.
- Search covers title, body, org, team, author and posts, with Unicode-aware highlighting and matching post excerpts. Input is limited to 160 characters.
- Org/team selections and author selections allow multiple values. Values within a set are alternatives; the two sets and search intersect. Conditions can be removed individually or cleared together.
- Loading, successful empty, filtered empty and failure have separate presentations. Fixed labels remain while values load; failure has a retry action.
- Opening a request clears only its new-reply marker. Selection uses request identity through filtering and refresh, and an expected disappearance after a comment does not become a read failure.
- The list header stays fixed; rows and detail scroll independently. Layouts below 720, from 720, and from 1,400 logical pixels have one, two and three columns. Light/dark modes are available.
- `j`/`k` select adjacent requests, and Escape closes the selection. These shortcuts do not run while the search input has focus, including IME composition.

The data includes 60 requests, a long title, Unicode text and a 36-reply request.
Detail is only a reading preview with the newest six replies and the first post; signing, decisions, comment entry, older-post expansion, recent decisions, persistence and network integration are outside this list prototype.
It neither reads credentials nor connects to a node.
The fixture's Read again actions (in the header and in the failure region) restore the fictional data; they are not evidence of a working transport.

## Verification and review

GPUI builds and tests run **only in GitHub Linux and Windows CI** for this prototype.
The workflow builds the native executable, runs the workspace's behavior and GPUI interaction tests, checks formatting and clippy, and runs explicit deciding-line mutants.
The mutants remove search, scope or author predicates, reply acknowledgement, search expansion and the row-opening callback, replace the failed-read presentation with empty, and replace the bounded list item with a button. Their logs are uploaded as review artifacts.
Linux CI additionally captures light/dark rendering at three widths and loading/empty/failure states in an isolated display.
The workflow's artifact is review evidence, not a release or an installation package.

CI compilation, simulated input and screenshots do not establish native screen-reader or Japanese IME behavior.
Those platform observations remain required before production; this prototype does not claim them.
There are no locally recorded GPUI build/test results.

For a CI display run, `PROTOTYPE_WIDTH` accepts 360–2,400, `PROTOTYPE_THEME=dark` selects dark mode, `PROTOTYPE_STATE` selects `ready`, `loading`, `empty` or `failed`, and `PROTOTYPE_LOCALE` selects `en` or `ja`.
The defaults are 1,000 pixels, light mode and ready data.
