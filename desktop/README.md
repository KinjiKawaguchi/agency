# Inbox prototype

This is a **disposable prototype**, not a production desktop client or a published component library.
It evaluates the approved inbox list on Windows and Linux using fictional data only.
Delete the entire `desktop` directory and its dedicated CI workflow to discard it; no node crate, Client API or shared workspace depends on it.
Both packages have publication disabled. Creating a public repository, reserving a crate name or publishing requires the project owner's explicit approval.

## Dependency boundary

This Cargo workspace is independent of the repository's node workspace and has its own lockfile.
It pins the official crates.io [`gpui` 0.2.2](https://docs.rs/crate/gpui/0.2.2) and the compatible published [`gpui-component` 0.5.1](https://docs.rs/crate/gpui-component/0.5.1).
The latter declares `gpui ^0.2.2`; the lockfile and CI guard require exactly one official GPUI package and reject Git dependencies and substitute backends.
This is an isolated evaluation of the older official baseline described in the survey, not adoption of the upcoming extracted API.
The Linux dependency constraint on `libc 0.2.182` retains the `ENOATTR` alias used by GPUI's archive dependency (`zed-async-tar` through `xattr 0.2.3`); resolving current `libc` fails before the app builds. The lockfile also selects compatible transitive packages. No dependency source is patched.
The production app may use the official Zed repository at an exact Git revision, under the [current dependency policy](../docs/desktop-components.md#build-on-the-existing-controls).
That migration is a separate change: this prototype retains the published baseline above.
The [device-key design](../docs/desktop-signing.md) needs protocol review before signing code; it does not block read-only UI work.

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
The fixture's Reload and Read again actions restore the fictional data; they are not evidence of a working transport.

## Verification and review

GPUI builds and tests run **only in GitHub Linux and Windows CI** for this prototype.
The workflow builds the native executable, runs the workspace's behavior and GPUI interaction tests, checks formatting and clippy, and runs explicit deciding-line mutants.
The mutants remove search, scope or author predicates, reply acknowledgement, search expansion and the row-opening callback, replace the failed-read presentation with empty, and replace the bounded list item with a button. Their logs are uploaded as review artifacts.
Linux CI additionally captures light/dark rendering at three widths and loading/empty/failure states in an isolated display.
The workflow's artifact is review evidence, not a release or an installation package.

CI compilation, simulated input and screenshots do not establish native screen-reader or Japanese IME behavior.
Those platform observations remain required before production; this prototype does not claim them.
There are no locally recorded GPUI build/test results.

For a CI display run, `PROTOTYPE_WIDTH` accepts 360–2,400, `PROTOTYPE_THEME=dark` selects dark mode, and `PROTOTYPE_STATE` selects `ready`, `loading`, `empty` or `failed`.
The defaults are 1,000 pixels, light mode and ready data.
