# Android inbox

## Compose inbox

`inbox` is the first screen module: kinds fold while keeping their counts; search
includes explanations, options, documents and posts; organizations, teams and
authors can be selected together. Search temporarily opens folded groups, marks
matches and shows a matching post excerpt. Applied conditions can be removed
individually or together. Empty, loading, failed reads and failed replica refreshes
have explicit states. Opening a request acknowledges new team replies.

`InboxScreen` takes immutable read and list state. `InboxRoute` reads a `NodeClient`
on the I/O dispatcher and reports selection to its caller. Wrap either in
`InboxTheme`. The application host owns enrollment; this screen module does not sign or send
decisions.

`InboxSnapshot.requestItem(RequestKey)` resolves a selected request with the node's
`mine`, `viewer`, people and read source. `InboxItemScreen` draws its title, decide
box and posts, newest first. Long feeds show six replies and a fold control, with a
jump to the initial explanation at the bottom. A proposal's document opens within
that first post. Posts use plain native text, including the context fallback;
a node advertising `richRequests` also supplies the typed explanation catalog.
Summary, background and every supported part stay within the author's first post.
Unknown parts/effects are ignored; malformed or oversized optional explanations
fall back to context without dropping the request. Empty content has no heading.
Source text never becomes a link, and recommendations/effects remain the author's
claims. Bar values keep unsigned integer precision; only their drawn lengths are
clamped. Adjacent small parts share a row in split layouts. Explanation-only text
also participates in search and first-post excerpts through one shared extraction.
A `mock` part carries a title, a static HTML document (at most 60,000 Unicode
scalars) and a text fallback. At most two mocks fit in an explanation; their pages
are excluded from its 30,000-character limit, while titles and fallbacks count.
`MockView` draws it inside the author's post in a
320 dp bordered frame with independent scrolling. An author heading precedes the
part title and frame, using the glossary's mock word in each language. The dark
frame uses the strong outline (#3a3e48); the light frame uses the hairline.
The fallback labels the frame
for assistive technology; previews, unavailable WebView providers and failed loads
show it as native text. Search uses the title and fallback, never the markup.
The page has no app origin (`loadDataWithBaseURL` with null base/history), no
JavaScript or bridge, no file/content access, no DOM/database storage and no network.
The Java jsoup parser reads the string without fetching or executing it, removes
navigation elements and attributes (including SVG links and animation), and preserves
inline CSS, inline SVG and data images. The first elements of the parsed head supply the protocol CSP, with
`form-action 'none'` and `base-uri 'none'`, plus DNS-prefetch-off before author markup.
Parsing and cleaning repeat until the result is unchanged; markup that does not
stabilize within three passes uses the native fallback.
Navigation and external resources are refused. Interception permits only `data:`
resources, including WebView's inline document load; navigating to them is refused.
Permissions,
new windows, downloads, file pickers and long-press actions cannot leave the frame.
A changed part gets a fresh WebView; discarded or failed views are destroyed.
No mock is rendered in decision confirmation or signing.

`MockSandboxTest` and `MockViewTest` exercise settings, resource/navigation refusal,
accessibility, fallback and disposal on the JVM. `MockRenderingTest` runs the actual
WebView on a disposable Linux emulator, checks an inline CSS card appears, saves
phone/wide light/dark captures, and checks a hostile page cannot contact a loopback
server through scripts, images, CSS, frames, forms, links or refresh. Run
`:inbox:assembleDebugAndroidTest`, then `android/inbox/tools/mock-emulator.sh` on a
Linux runner with KVM and Android 35 Google APIs. The `mock-webview` CI job runs it;
JVM previews alone do not verify HTML rendering.

`DecisionInboxScreen` and `rememberDecisionSession` provide the reusable decision
flow. State is scoped to the canonical home-node identity and authenticated account.
Tag every read with its originating scope using `DecisionInboxRead`; stale reads
from another node/account are hidden.
Confirmation precedes submission unless the owner opts out; the reusable settings
row can restore it. The host persists that preference. A replaced, added or removed
explanation (including malformed optional JSON and plain context/document changes)
holds both decisions and comments without losing the draft. Acknowledgement forces
the next confirmation. Changing the title, options or target also cancels an open
confirmation. Replies alone do not cancel it.

The injected suspend callback receives an immutable `DecisionAttempt`. Its command
identity, response and decision-log notes (`title` and `choiceLabel`) stay fixed
across retry; only the attempt number changes. Notes preserve the node-provided
text, with the node's whitespace trimming and 200-code-point limit. They remain
outside the signed envelope.
The host must retain and retry the same signed envelope for that command. The
callback returns `DecisionResult`: accepted, retryable, refused, unexpected, or
expired. A retryable result must carry the retained envelope's original `at` as
`signedAt`, including when the home node cannot be reached. `decisionHttpFailure`
classifies failed HTTP calls like the web: 408/425/429 and 5xx are retryable; other
4xx responses are refused except the exact admission-guard `SIGN_IN_AGAIN` 401.
That 401 and Access's 3xx redirects yield `Retryable(kind = SIGN_IN)`. Never follow
these redirects. The session calls the injected `onSignInRequired`; the host runs
its sign-in handoff, preserving the session and retained envelope. After verifying
fresh admission for the same node/account, call `resumeAfterSignIn(scope, ready)`
to send the same command again. Ordinary retry is blocked while sign-in waits;
completion for another scope, failed admission, and expired envelopes cannot send. The Android host treats a 2xx response as taken by the home node, including background delivery to another team. Unknown statuses and unexpected exceptions
stop submission without exposing exception details.

A retryable result that is not a sign-in is sent again by the session itself, as the web and the iPhone do: after 5 s,
15 s, 1 min, 5 min and then every 5 min (`retryWait`), or after the `Retry-After` the node named on the write when that
is longer (whole seconds, at most an hour; `DecisionReply.retryAfterSeconds`). The row keeps the time (`nextTryAt`), says
it (`decided.retryingAt`, or `decided.retryingNow` once due) with the last reason as a bare line, and offers Send again
(at once) but not discard, as the web's sending tray. A host passes `canSendNow(command)`: a decision of an org that is
not read yet, or of a connection that is no longer current, waits, and `wake()` tries what is due once it can send.
A kept decision restored from an earlier session has no time and is tried at once.

What the team's node refused after the home node took a decision comes from the node's decision log
(`GET /api/decisions`, read with the inbox: `InboxSnapshot.refusedLater`). It is said with the web's words
(`decided.refused`) on the row of a decision made in this session, or on a row of its own, with nothing to do.

Sign-in rows explain the wait, once at the head of a group of them; the group's other rows show their tag. Refusals show the node's reader-facing
reason, passed through `DecisionReason.fromNode` (500 code points, display-safe,
with the status retained); do not pass response bodies or diagnostic exceptions.
Unknown reasons remain the node's words, as on the web. The host must supply
the suspend `onDiscard(command)` when it retains envelopes: before returning, remove that
command's retained envelope and cancel any host-level retries, including retries
waiting for sign-in. Serialize this with the host's sender so discarded commands
cannot be submitted later. `DecisionSession.discard` calls it once before removing
the row and restoring the draft; use this method for discard actions. Retry and duplicate discard are blocked while cleanup is suspended. If cleanup
fails, throw: the row stays available for another discard, and no fresh decision
is enabled. Discard does not revoke an envelope the node has already received.
The UI moves a request to recent decisions before invoking the callback. Results from another attempt,
node, account or session cannot change current state.
Retries preserve `signedAt`; a changed timestamp stops the attempt. The flow
refuses retry after seven days using the node's whole-second boundary, and the
screen refreshes expiry at that deadline. It checks again when Send again is
pressed, including after the app resumes. Expiry does not sign again: discard and
a fresh owner action create a new command. The host must also check the retained
envelope's expiry immediately before network submission; its signature and
durable storage remain the host's responsibility. Recent decisions share the
list conditions; failures remain visible as on the web. An accepted request can
return when the node lists it with a new post; pending and failed decisions still
hide it. Text exceeding 4,000 Unicode code points cannot be submitted.
`ready` must include the host's current signing/admission checks. This module keeps
only in-memory UI state. The [application host](app/README.md) provides biometric
signing, durable retention and submission; authoritative history loading remains
separate. Release admission stays disabled. An application can construct a
`DecisionSession` with its retained coroutine scope and verified restored flow.
`DecisionInboxScreen` also accepts an extra selection slot and an open callback
so root-signature instructions share its list without resetting decision state.
Only before retaining or sending anything may a host throw `DecisionNotSent` to
restore the draft after a cancelled or failed signing operation.

The host retains an `ItemDraft` for each request and supplies `canSend` after its
device and explanation checks. Choosing and writing update that draft; pressing an action emits an
`ItemResponse` for later confirmation and sending, with the exact `answerWith`.
Comments omit the selected option; questions also accept text without an option.
Comments are trimmed with the node's Unicode whitespace rules before counting and
submission. Over 4,000 Unicode scalars, the shared box shows the excess in the
warning colour and holds both actions; the original draft stays editable.
Unknown request/action kinds and requests outside `mine` remain inert. The back,
team-filter and failed-read retry callbacks return to the host. Moving to another
request resets the reading position, folds and document, and cannot reuse its draft.

`InboxLayoutScreen` measures the available width, including a split window. Below
720 dp it draws either the list or the selected item; from 720 dp it draws a 340 dp
list beside the item. From 1,400 dp the list is 360 dp and the item has a separate
390 dp decision column. Pass the supplied `InboxLayout` to `InboxItemScreen` and
its `isSplit` to `InboxScreen.showExcerpt`. The slots keep selection, drafts,
root-change navigation and system back handling in the application host. They
retain saveable pane state when a phone switches between the list and the item.
The list controls remain above its own scroll area, independent of the posts.

When less than half of the inline decision box is visible, the item draws a bottom
bar. Before the draft is ready it opens the same box in a bottom sheet on a phone,
or a centered modal on wider windows. A ready draft exposes the primary action
directly and a comment opener where applicable. The host's `canSend` still gates
every response. Other readers and unknown request kinds have no bar. The fixed
decision column has its own scroll area and needs no bar. Put the application's
navigation in `navigationBar` with its system inset; the item meets it without a
gap. The caller provides the space above the keyboard and the system bars.

The node's wire values are retained; display copies replace hidden characters using
the shared label vectors. Fixed English and Japanese words come from the web:

```sh
node android/tools/inbox-words.mjs
# After reviewing an intentional wording change:
node android/tools/inbox-words.mjs --write
```

The wording check also holds the English work vocabulary: **Task**, **Project**
and **Sub-task**. It checks the fixed inbox wording and the app's string and plural
resources. Authored request text and wire names such as `tickets`, `epic` and
`WorkItem` are preserved; the shared explanation sample is request content.

All modules are included with JDK 17 and SDK 36:

```sh
android/gradlew -p android :inbox:testDebugUnitTest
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
Layout previews cover all three widths in both themes, the 720 dp boundary, long
posts with ready and unready drafts, and the modal's content. Rich explanation
previews use the shared request sample at all three widths in both themes,
including scrolled phone views of the table, bars, checklist, caution and source.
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

### Read-only talk list

`TalkListRoute` in `:inbox` owns one in-memory list session per admitted
`ConversationClient`; the app supplies `onOpen(ConversationKey)`. Recreate the
client on account/home changes. Leaving the route cancels its work and discards
its query and answers. `TalkWorkspace` combines it with a conversation reader
inside the admitted app host. Opening a list row never moves a read mark.

The first read has skeleton rows, without counts or an empty claim. Node search
keeps the last answer while pending or failed; only a successful complete empty
answer says there is no match. A partial answer names the unread teams. Search
is debounced; a stale success or failure cannot replace a newer query. HTTP 403
hides the list and stops requests until a new admitted client exists. Guests send
no requests and see no list; an unsupported node gets the shared unavailable
sentence. A search failure uses one fixed sentence and a worded retry; no
node diagnostic is displayed. The query stays in this session only: never in
storage, metrics or failure reports. A failed list read uses the shared page-read
failure sentence.

Agent and waiting counts come from the unfiltered answer. New-reply counts come
only from the node; an absent count stays absent, and a total is shown only when
all listed counts are known. Team filters use both org and team. The list offers
no composer, retained-message storage or device-local read marks. Shared words
are checked by `node android/tools/inbox-words.mjs`, including the talk catalog.

The conversation reader keeps chronological rows and starts at the newest end,
with older rows folded. It has no composer. Only a visible row's end permits a
read mark; fetching, precomposing or hiding the app does not. The node's answer
alone changes the list's unread count. A mark failure is quiet: the conversation
and last node count stay; 404 is ignored and 403 stops marking for the talk
session. One retry per newest entry is permitted when it becomes visible on a
later opening or explicit re-read. No timer retries a failed mark. A conversation
read failure retains its last read with the shared notice; a missing conversation
has its own empty region. Missing `readAt` is still loading, never "nothing written".

The admitted host offers talk only to an owner. Leaving that home or account
cancels the talk session and drops its in-memory entries, query and selection.
Search and conversation state are excluded from Android saved state; no query
is persisted, logged, measured or included in failure reports. Read marks belong
to the node, not to local storage.
