# Desktop app for Windows and Linux

This Cargo workspace holds the Agency desktop app and the parts it is built from. Workspace packages have publication disabled. Creating a public repository, reserving a crate name or publishing requires the project owner's explicit approval.

| Crate | What it is |
|---|---|
| [`agency-desktop`](#the-app) | The app the release builds package. It opens its window and, for a disposable node, the inbox; the sign-in comes next. |
| [`desktop-client`](crates/desktop-client/README.md) | The Client API read boundary and startup compatibility check. The app uses discovery in its explicit development mode. |
| [`desktop-components`](crates/desktop-components/README.md) | Reusable filter bars, read messages and skeleton bars. The caller owns policy, words and actions; the app's inbox and talk screens compose them. |
| [`desktop-decide`](crates/desktop-decide/README.md) | Deciding with the app's own device key: the prepared decision, the one request to the platform's key provider, and the document made only from a signature that verifies. No platform code; a recording fake provider in tests. |
| [`desktop-inbox`](crates/desktop-inbox/README.md) | The production inbox adapter and state: scoped identity, filters, reply acknowledgement and refresh completion. Independent of GPUI; shell wiring follows. |
| [`desktop-notify`](#reply-notifications) | The system's notifications: the session's notification server over D-Bus on Linux, a toast of the app's Start menu entry on Windows. Text only; no GPUI. |
| [`desktop-pairing`](crates/desktop-pairing/README.md) | The home node as pairing sees it, over the Client API: the request to add this device and the keys the node lists, as `desktop-decide`'s `DeviceNode`. Holds no key and signs nothing. |
| [`desktop-speech`](#voice-input) | Voice input's recognizer: Windows' speech recognition (its dictation, Microsoft's online recognition) behind a trait, none on Linux, and the rules that put finished words into a field. No GPUI. |
| [`desktop-talk`](crates/desktop-talk/README.md) | The talk state: whether the account has talk, the list of agents and its filters, the totals the node gave, when the read mark moves, the custody note, which replies are told, the text of a message and one send (asked once, posted again as the same bytes, written again as a new message). Independent of GPUI; the screens follow. |
| [`desktop-words`](crates/desktop-words/README.md) | The inbox's English and Japanese words, generated from and checked against the web's. |

## The app

`agency-desktop` with no argument opens the app's window. `agency-desktop --smoke` is the release builds' start test: it opens the window, waits until a frame has been drawn and shown, and exits 0. It exits 1 when the window cannot open or no frame is shown within 30 seconds, and 2 for unknown arguments. It reads no node, account or network and writes no data. On Windows the app has no console window, so its messages reach only a redirected standard error.

`agency-desktop --node https://home.example.com [--language en|ja] [--appearance light|dark]` is the signed-in app for a node (`https`, or `http` on a loopback host for a disposable one; the address has no path). It asks the system's secret store (Windows' Credential Manager, or the Secret Service on Linux) what is kept for the node. A kept token opens the inbox read with it; nothing kept shows the invitation to sign in, which opens the system browser at the node's page and waits for it on a loopback port that the screen names, for the person to compare with the node's page (protocol, "App sign-in"). Cancel stops the wait. A token the node sends back to sign in, or answers for another account, is forgotten and the sign-in screen says it expired. A machine with no secret store, an unreadable one, a node that does not sign the desktop app in, and each failure of the sign-in have a sentence of their own (`desktop-words/src/signin.rs`). The app reads the store and the node on threads of their own, through `signin/bridge.rs`, which answers the store's and the browser's calls on the main thread; no token is shown or logged. The address is given on the command line until the app has a screen to enter it.

For a disposable local node, `agency-desktop --development-node http://127.0.0.1:4711 --language ja` checks discovery with the actual executable's version and build platform. The language is `en` by default; `ja` selects Japanese. This mode uses the bounded development transport: only literal loopback addresses on ports 4700–4799, without credentials, redirects or proxy settings. Without an account it reads only `/api/about`, off the UI executor, and compatible versions do not establish admission. `--development-account alice` (a protocol identifier, given once) opens the production inbox list instead: the app reads `/api/about`, `/api/me` and every team view of that node off the UI executor. Discovery or `/api/me` failing fails the read; a team whose view fails leaves the teams read on the list, with the failure above them and no count until every team is read. The list shows its loading, unreadable, empty and kept-after-failure states with one reason line per kind of failure (unreachable, refused, other) in the chosen language. Opening a row shows that request read-only, as the web's open request: beside the list from 720 px wide, in its place below that with the way back. Its posts come the newest first, six before the older ones fold, with the first explanation last: the request's structured explanation as the web draws it (summary, background, and parts: text, changes, tables with the author's pick, bars, checklists, cautions told as the author's, sources, and mocks told in their words, since the app draws no HTML), with small parts two to a row where both fit, or its context as plain text when the node does not list `richRequests` or the request has none. The web addresses in the explanation's free text are links that open in the browser, by the web's rule (agency#2307): not in the labels of a change or of bars, and never in a mock; and its document as the Markdown it is written in; a change held for the root key shows the command that signs it. The keys j and k open the next request and the one before, in the list's order, as on the web's desk: the decisions, then the questions, a folded group left out; a key with a modifier or typed in the search moves nothing. Times say how long ago in the browser's words, which the word generator takes from `Intl.RelativeTimeFormat`. Deciding is not part of the app yet. `--appearance light|dark` fixes the theme for captures; without it the app follows the system. Sign-in will supply its own transport in a separate slice.

The window distinguishes checking, compatible versions, unreported compatibility (discovery 404), an app update, a node update and a failed read. A read can be retried after it finishes. The node update notice does not assume the viewer owns the node. Native startup tests cover these outcomes and the binary identity; `ci/startup_captures.py` captures the real window in English and Japanese against an isolated HTTP server on Linux (the `desktop-captures` workflow, run by hand). It also checks that the server receives only discovery with the expected headers. The normal and smoke modes never construct a transport.

`ci/waiting_captures.py` (part of the same run) captures the page that asks to be added while its request waits, for one org, for two, and for two of three with "How it is approved" open (`--capture-waiting one|two|two-of-three`, `agency-desktop/src/capture_waiting.rs`), made in the same way as the next ones.

`ci/ended_captures.py` (part of the same run) captures what ended and cannot go on: the page that asks to be added, the chat and the inbox, each with the reason closed and open. The capture build starts them with `--capture-ended page|message|decision closed|open` (`agency-desktop/src/capture_ended.rs`): the app's own views, over samples that are in the program, with keys that are only in memory. No node is asked and nothing is written. The flag is in the build of the `capture-fixtures` feature alone, and the start tests of a release fail when the packaged app takes it.

`ci/signin_captures.py` (part of the `desktop-captures` run) signs the real app in against a disposable node (`ci/signin_node.py`: the handoff, the redeem with its S256 check, and an inbox that only the handed-over token reads) with a real Secret Service on the session bus (`gnome-keyring`, unlocked with an empty password). The browser step is driven by the script: a stand-in `xdg-open` records the address the app opens and the script comes back to the app's loopback port with the code. It captures, in English and Japanese, the invitation, the wait for the browser, the inbox after a sign-in, an expired sign-in, a node that does not sign the app in, and a machine with no secret store, and checks that a cancel redeems nothing, that the node saw each read with the token and only then, that a later start uses the kept token and opens no browser, that a token the node sent back is forgotten, and that the token is in none of the app's logs.

`ci/talk_captures.py` (the next step of the same run) signs the app in as that script does, against the same node with a list of agents added (`/api/conversations`, from `testdata/conversation-list.sample.json`, with counts of replies not read), and captures, in each language, the inbox with the rail that leads to talk, the list of agents, the conversation a row of the list opens (read with the token, from `testdata/conversation.client.sample.json`), the page of a node that does not answer (talk stays in the rail, with the read to be made again) and the inbox of a node that has no talk (no rail).

### Reply notifications

While signed in, the app reads the conversations that await an agent's reply every 3 seconds, and the list of agents that says which every 15, as the web's notices do (`src/replies/`). A reply that was not in its conversation before is told as a notification of the system, in the web's words (`desktop-talk`'s `reply_notice`): the agent's name for one, a count for several, no name when the node hides titles, never the words of the reply, and nothing for a reply in the conversation on the screen. On Linux `desktop-notify` sends it to the session's notification server (`org.freedesktop.Notifications`, with the body's markup characters written as text), which its test checks against a stand-in server on a private session bus. On Windows it is a toast under the app's identity (`APP_ID`), which the process claims at start and the installer's Start menu entry carries (`AppUserModelID`): Windows shows a toast only for an app that a shortcut names so, so a build run without the installer shows none. A click on the notification opens nothing in the app.

### Voice input

On Windows the talk box has a **Voice input** button (`src/talk/send/voice.rs`, `desktop-speech`): Windows' speech recognition turns what the person says into words in the field, and nothing else. Only phrases the recognizer finished go in, at the cursor, as part of the draft; what it still guesses at is shown under the field and let go when it stops. Nothing is sent, signed or read as a command by the voice: the send button and Ctrl and Enter stop the listening first, and the button is held with the field while a message waits to be sent again. It listens in the app's language and stops at **Stop**, a send, going back to the list or to another page, the window losing the focus, and Windows' own end after a long pause.

Windows' dictation is Microsoft's online speech recognition, so the audio leaves the machine: the first press of each run of the app says so and listens only after **Agree** (`desktop_speech::Agreement`, kept in memory). A recognizer of the system that ran on the machine would listen at once (`Recognizer::sends_audio_away`). The errors Windows gives (online recognition off, the microphone refused, none, no network, a language without speech) are said in the app's words with the setting to change (`desktop-words/src/voice.rs`). Linux has no recognizer of the system's, so the app gives none there and draws no button: no speech leaves the machine for a service the person did not choose. The Windows adapter (`desktop-speech/src/windows.rs`) is compiled and checked by clippy only on the Windows runner; the box's behavior is tested on Linux with a fake recognizer.

On Windows the app links the C runtime statically (`.cargo/config.toml`, read when Cargo runs in `desktop/`, as CI and the release build do), so it needs no Visual C++ redistributable. GPUI draws with Direct3D 11 on Windows and Vulkan on Linux; on a machine without a GPU, Windows' software adapter and Mesa's software Vulkan draw it.

[`packaging/`](packaging/README.md) holds what the packages put around the binary: the Linux menu entry and icons, the Windows icon, and the Linux run-time libraries for the Debian package's `Depends`.

CI starts the debug build once with `ci/smoke.py`: on Linux under a virtual display with software Vulkan (it prints `vulkaninfo --summary` first), on Windows on the runner's desktop. The app's own lines, with GPUI's log, are kept in `artifacts/smoke-*.log`. On Linux, `ci/check_depends.py` requires the package of every library the binary links to be in `Depends`. On Windows, `ci/check_windows_imports.py` requires the executable to import no Visual C++ runtime, directly or delay-loaded; `ci/test_windows_imports.py` runs it on synthetic executables that it must refuse. `ci/app_mutants.py` removes the quit after a shown frame and, on Linux, the window's activation (the start test must then still be running 10 seconds after it began, where `ci/smoke.py` stops it and everything it started, which `ci/test_smoke.py` checks on stand-in runs; without the activation no event wakes GPUI's X11 loop after the window is mapped on a display with no window manager, so no frame is ever requested), a linked package from `Depends` (the check must then name it), and the import check's deciding lines (its test must then fail). Removing the static runtime line has no mutant: it would rebuild all of GPUI on Windows, so the import check of the built executable is the evidence.

The Windows executable imports `icuuc.dll` and `d3dcompiler_47.dll` from the system, so it needs Windows 10 version 1903 or later.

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
The Linux constraint `libc =0.2.183` retains the `ENOATTR` alias used by the archive dependency (`zed-async-tar` through `xattr 0.2.3`); libc 0.2.190 removes it on Linux, and `mio` 1.2 (which the current `tokio` needs) asks for 0.2.183 or later.

Production may proceed on this official Git baseline under the [current dependency policy](../docs/desktop-components.md#build-on-the-existing-controls). The app's Client API reads, startup compatibility notice and production inbox are separate changes.
Signing adapters follow the reviewed [device-key design](../docs/desktop-signing.md) and still need provider qualification; read-only UI work can proceed.

### Upgrading the pins

1. Select a full commit from the official Zed repository and a component commit that builds against it. Change the two workspace dependencies and the identical GPUI patch together. If no component commit is compatible, omit it and review the replacement control work; do not use a substitute backend or edit upstream APIs to force a match.
2. Regenerate `Cargo.lock` in an isolated dependency-resolution environment and review every changed source. Commit it; both platform runners use `--locked`. Neither production nor component packages may enable publication.
3. Run the source guard and its refusal tests/mutants, then native build and all behavior/interaction tests on GitHub Linux and Windows (`desktop-windows` by hand for Windows), clippy and the deciding-line mutants on Linux. Run `desktop-captures` by hand and inspect the light/dark states and all widths before asking for review.
4. Record the new pins, reason, compatibility evidence and any migration work here. When an official extracted GPUI release becomes available, evaluate it through the same process instead of changing sources automatically. Native IME and assistive-technology qualification remains separate from CI.

The component library supplies retained text input, focus handling, list items, buttons and themes.
The app composes them in its own modules; this workspace promises no public library or stable API for them.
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

GPUI builds and tests run **only in GitHub Linux and Windows CI** for this workspace.
A pull request runs them on Linux: `desktop-prototype` builds the native executable, runs the workspace's behavior and GPUI interaction tests and checks formatting and clippy, and `desktop-mutants` (advisory) runs explicit deciding-line mutants. Windows runs `desktop-prototype` after a push to main, each night, by hand and before a release (`desktop-windows`, `desktop-release`).
The mutants put the deciding lines of the app's words and of its components wrong (the client's, the inbox's, the deciding model's and the talk's have their own scripts). Their logs are uploaded as review artifacts.
The `desktop-captures` workflow (run by hand from the Actions tab) captures the app's screens in light and dark, at several widths, in an isolated display on Linux.
The workflow's artifact is review evidence, not a release or an installation package.

CI compilation, simulated input and screenshots do not establish native screen-reader or Japanese IME behavior.
Those platform observations remain required before production; this workspace does not claim them.
There are no locally recorded GPUI build/test results.

For a CI display run, `PROTOTYPE_WIDTH` accepts 360–2,400, `PROTOTYPE_THEME=dark` selects dark mode, `PROTOTYPE_STATE` selects `ready`, `loading`, `empty` or `failed`, and `PROTOTYPE_LOCALE` selects `en` or `ja`.
The defaults are 1,000 pixels, light mode and ready data.
