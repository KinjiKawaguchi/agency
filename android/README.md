# Android client

The Kotlin Client API module reads an admitted home node and checks device
enrollment. It has no UI or private-key implementation. It provides the API boundary
for the planned Compose app and hardware key adapter; signing is described in
[the Android signing note](../docs/android-signing.md).

`client` is a JVM module so its API and pairing tests run on Linux without an
emulator. `protocol-probe` is a separate build that measures Rust/JNA packaging
and exercises it on a hosted 16 KB Android runtime.

## Client boundary

- `NodeAddress` accepts an HTTPS origin, or literal loopback HTTP for a test node.
  It refuses credentials, paths, query strings, fragments and invalid ports.
- `NodeClient` sends the Android release and Client API headers, checks discovery,
  and reads every team before returning a complete `InboxSnapshot`. Call its
  blocking operations on the app's I/O dispatcher. Redirects are refused; reads
  have 10-second connection/read timeouts and a 4 MiB response limit.
- Ordinary API fields are extensible. Unknown request kinds are inert and grouped
  under Needs a decision; unknown turns are not treated as the owner's turn.
  `mine` and `waitingOnViewer` come from the node. Missing required lists fail the
  read. An omitted optional thread or root-change list means none, as specified by
  the API. Any present `guest` field suppresses owner-only root changes.
  Each snapshot retains its source kind, read times and refresh error alongside
  the kept view. Unknown source kinds provide no assurance of freshness.
- `requestHardwareDevice` takes public identity derived by the Rust facade from
  a key whose hardware custody the platform adapter has checked. It requires
  `deviceCustody`, sends `hardware`, and compares the returned key, id, code and
  custody. The exact stale write-token error permits one fresh-session retry;
  other failures do not. A request remains waiting until the selected org lists
  the key. Signing uses that membership's id, including an owner-chosen device id.
  Device labels use the node's Unicode whitespace trimming, 1–80 code point limit
  and hidden-character rules; invalid labels fail locally with a specific message.
- The module neither obtains nor persists admission credentials. Production
  Android sign-in is separate from enrollment; it does not reuse Apple's app
  handoff. Tests use a disposable loopback fixture node and public pairing data.
  Software key generation and a production fallback are absent.

## Checks

Use JDK 17. The wrapper pins Gradle 8.13 and verifies its distribution hash;
Kotlin is 2.3.21. Build outputs must go to an absolute disposable directory:

```sh
export ANDROID_OUTPUT_DIR="$(mktemp -d)"
android/gradlew -p android :client:build --console=plain
rm -rf "$ANDROID_OUTPUT_DIR"
```

The tests read [shared Client API fixtures](../testdata/client), including a
loopback HTTP server bound only in ports 4700–4799. They cover compatibility,
origin and redirect boundaries, complete reads, owner turns, unknown fields and
kinds, guest restrictions, enrollment identity and one-time token refresh.
No live node is contacted. CI runs on Ubuntu with a Gradle dependency cache.

## Compose inbox

`inbox` is the first screen module: kinds fold while keeping their counts; search
includes explanations, options, documents and posts; organizations, teams and
authors can be selected together. Search temporarily opens folded groups, marks
matches and shows a matching post excerpt. Applied conditions can be removed
individually or together. Empty, loading, failed reads and failed replica refreshes
have explicit states. Opening a request acknowledges new team replies.

`InboxScreen` takes immutable read and list state. `InboxRoute` reads a `NodeClient`
on the I/O dispatcher and reports selection to its caller. Wrap either in
`InboxTheme`. The application host, enrollment, responsive columns
and sending actions follow separately; this module does not sign or send decisions.

`InboxSnapshot.requestItem(RequestKey)` resolves a selected request with the node's
`mine`, `viewer`, people and read source. `InboxItemScreen` draws its title, decide
box and posts, newest first. Long feeds show six replies and a fold control, with a
jump to the initial explanation at the bottom. A proposal's document opens within
that first post. Posts use plain native text, including the context fallback;
structured explanation parts follow separately.

The host retains an `ItemDraft` for each request and supplies `canSend` after its
device and explanation checks. Choosing and writing update that draft; pressing an action emits an
`ItemResponse` for later confirmation and sending, with the exact `answerWith`.
Comments omit the selected option; questions also accept text without an option.
Unknown request/action kinds and requests outside `mine` remain inert. The back,
team-filter and failed-read retry callbacks return to the host. Moving to another
request resets the reading position, folds and document, and cannot reuse its draft.

The node's wire values are retained; display copies replace hidden characters using
the shared label vectors. Fixed English and Japanese words come from the web:

```sh
node android/tools/inbox-words.mjs
# After reviewing an intentional wording change:
node android/tools/inbox-words.mjs --write
```

Opt in to Android tasks with `-Pcompose=true`, JDK 17 and SDK 36:

```sh
android/gradlew -p android -Pcompose=true :inbox:testDebugUnitTest
```

The unit tests include host-side Compose interactions with Robolectric. Its pinned
Android 35 runtime is a Gradle dependency included in the CI cache; tests use
[offline runtime resolution](https://robolectric.org/configuring/#system-properties).
The
[Compose Preview screenshot tests](https://developer.android.com/studio/preview/compose-screenshot-testing)
render shared fixtures on Ubuntu CI, with phone light/dark states, a wide list,
folded groups, applied conditions, failed replica refreshes and a hit in a long
thread. Item previews cover the decision box, questions, a 40-post feed, the initial
explanation, a wide content column and a request addressed to another reader.
No emulator is needed. The preview plugin
is pinned to the standalone release compatible with the current AGP toolchain;
migrating to AGP test suites is separate from this screen slice. Preview fixtures
and rendering dependencies belong to test source sets only.

The build embeds the checked wording JSON and preview fixture JSON as generated
constants so Layoutlib and the app read the same data. Preview fixtures remain
outside the library's production source set.

The workflow compares previews against the committed reference images. To review
an intentional visual change, dispatch `android-inbox` on its branch with
`update_references` enabled, download the `android-inbox-previews` artifact, and
inspect its images before committing the updated references. Pull requests always
run comparison without replacing their references.
