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
A `page` member of the explanation (capability `requestPages`) is read as the node bounds it:
`html` and `fallback` are not empty (white space alone is empty), at most 200,000 and 2,000 Unicode
scalars, with no control or hidden character beyond the line breaks, tabs and carriage returns a
page may hold and the line breaks of a fallback. A page that is not so is left out and the rest of
the explanation stays. A node without the capability gives none, whatever it sent. The page's text is
outside the 30,000-character limit and its fallback is inside it; search uses the fallback and never
the page. No screen draws it yet.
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
Unknown reasons remain the node's words, as on the web, on one line: source notices, refusals and retryable
reasons are drawn as single-line labels, and the kept reason and retry eligibility do not change. Inbox times use the
reader's locale; a time that is not the node's UTC form (`2026-12-01T12:00:00Z`) draws the web's `time.unknown` words,
never the raw value, and sorts after readable times in each order. Replica fetch times use the same formatter.
The host must supply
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
durable storage remain the host's responsibility. What was handled shares the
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

All modules are included with JDK 25 and SDK 37.1:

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

### The four-entry shell

The admitted host opens the existing inbox, talk, organization tree and voice
settings through `AppShell`. Below 720 dp the entries sit at the foot of the
screen; at wider widths they form a rail. Words are bound to the shared `nav`
catalog. Talk remains absent for a guest or a denied session; organization reads
require the host's admitted source. An unavailable destination is never replaced
with an invented empty answer.

Leaving Talk uses its navigation boundary before changing the destination, which
stops voice capture. Settings use the same application-owned voice preferences
as the composer, check the current service package before recording consent and
never create a recognizer. Home-node and sign-in actions retain their existing
locations until their settings rows exist.

The settings tab is a list of rows in groups (`SettingsScreen`): a row is one
`SettingsRow` and one line in `HostSettings`, and a group is drawn only when it
has a row. A row's value is a `Reading` of the text the app or the node gave: a
whole one is drawn as text, a bar stands while it is read, and the web's "could not
be read" stands for one that failed or is only in part; it is never a stand-in for
an answer. A row opens under the way back, its name and the line the web says of
it; the open row is looked up among the rows given now, so one that is gone is not
drawn open. The voice row is the first. `VoiceSettingsPane` draws its own header
only outside this frame (in the composer). The words are the web's
(`settingsScreen`), read by `android/tools/settings-words.mjs`.

The home node's row is for a member whose node can say its version
(`HostState.nodeFacts`). Its value is the inbox read the host already made: only a
whole read says "connected", a bar stands while it is read, and any other case says
it could not be read. Opened, it names the node's host and port (the origin the app
is paired to, without its scheme), the node's version and the same state. The version
is read when the row is opened, once, through `AdmittedHomeNode.nodeVersion` (the lease
and the delegate checked either side, a sign-in end ends the admission) from `/api/about`:
text of 1 to 64 characters with no hidden character, or it is not shown. The web's
card of push subscriptions and its card of other home nodes are not drawn: Android's
notices have their own design, and the app's own "change node" does the switching.

The row of the orgs' people is the owner's (`GET /api/orgs/{org}/members`, offered by the node's capability
`members`); the node says who the owner is by answering 403 or 404 to anyone else, and such an org is left out of the
reads, the count and the picker. The reads are made when the settings are shown and again when the app returns to them,
never in the background; a sign-in end stops them for good. The row is left out until they have answered and when no org is
readable; it stays when a read failed, so that an outage does not take it away. Its value is a count of a whole read of every
readable org: a read that is only in part says it could not be read. The reader reads only the fields it lists (a key, an
address, an email or a phone is never kept), checks that the answer is for the org asked, that every id has the form of an id
and every time is a time, makes each text someone wrote printable and cuts it to 200 code points, and refuses the answer whole
otherwise. Text is drawn plain, with no link. The changes that wait for the root key's signature are listed with the node's own words (English, as on the web), each made printable and cut like any other text.

The row of the orgs' change histories is the owner's too (`GET /api/orgs/{org}/history`, the capability `history`), read and
kept like the people row, and it has no value at its end: the node does not say which version is the latest. The first page of
each readable org is read when the settings are shown; later pages are asked for after the last version held, never from text,
and one that fails says so and can be asked again (it never reads as the end). The reader refuses a page whose versions are not
consecutive from the one after the page before, a kept version without a time or a signature word it knows (`valid`,
`invalid`, `notChecked`; any other word refuses the page, and nothing reads as valid unless the node said so), a version the
node does not keep that carries any of a kept one's fields, `more` on an empty page, and more than 200 changes in a version. A key is
named only beside a valid signature (a valid signature without its key refuses the page), exactly as the node gives it; a fork is drawn whatever the signature says, and an absent
`follows` says nothing. The unit, the agent and the agent's note are not read. See #3831 for how a version signed by an agent's or
a unit's key is told apart from the root's.

The row of the browsers and apps that sign is the account's own (any member; no guest), in the security group. It reads the list
the pairing already reads (`HomeNode.devices()`, admitted like every read of the node), when the settings are shown and again when
the app returns to them, never in the background; a sign-in end stops the reads. Its value is how many devices the account has: the
distinct ids over its orgs, a bar while the list is read, and the web's "could not be read" when it could not be. Opened, it lists the
devices by their names (made printable and cut to 200 code points, plain text) and never a key. The web puts the pairing of this
browser in the same row; Android keeps it in the inbox where it is built. No mark is drawn for which device is this one, and asking to
remove a device is not here: the web's word for the mark is about a browser, and removing is a change that needs a way to sign it.

The row of where notices are sent is the account's own too (any member; no guest), in the notices group. It reads the two lists the node keeps of its destinations
(`GET /api/push/subscriptions`, the browsers, and `GET /api/push/tokens`, the apps; a node that answers 404 for one sends nowhere of that kind, which is an answer),
when the settings are shown and again when the app returns to them, never in the background; a sign-in end stops the reads (the same lifecycle as the devices row:
`rememberHomeRead`). Its value is how many places there are, from a whole read only. Opened, it lists each place by the name it registered with (made printable and cut to
200 code points), its kind and when it registered; the endpoint, the token, the keys and the device it names are not read. The row is named by the pane's own words, not by
the web's 「通知とウィジェット」, since Android has no widgets. Stopping a place is its own change.

The row of the notices this app makes itself, by reading the node while it is closed (`docs/data.md`, "Android notices while the app is closed"), is any member's too, and first in the
group. Its page has a switch for each kind: a request, a reply, a device waiting to be added, a change held for the owner's signature, and a team's node that does not answer for 24 hours and answers again. The last is there only
toward a node that gives `teamNodeNotices` in `/api/me`; the row's value counts the kinds that are on among those the page shows.

The row of the plugins the node can run is the owner's alone (a guest has none, and a node that answers 403 or 404 for the list has none to give: the row is left out), in the org group after the
history. It reads `GET /api/plugins` when the settings are shown and again when the app returns to them, never in the background and never polled; a sign-in end stops the reads. Its value is how
many are on, from a whole list only. Opened, the plugins the node can run in its order, the ones that are on first, each with its name and what it reads (the node's words, made printable), where
it is attached while it is on (by the unit's name from the chart of its org, read when the pane is opened and only for the orgs the account lists; the org's name before it where the attachments are
in more than one org; the unit's id where the chart cannot be read), the keys it uses by name and whether each is set (never a value; that they could not be read where the node could not tell), and
the switch at its end (`POST /api/plugins/<id>/on` or `/off`, a plain write of the account session). The list changes only from the node's answer to the switch, never ahead of it: a switch that is out
is a button that says so and is not pressed twice; an answer for another plugin or the other state, a 5xx and a switch whose answer did not come may have taken effect, so the list is read again and
neither a plugin's state nor the count is shown until it answers; a refusal keeps the line as it was and says so in the agreed words (never the node's own). Attaching a plugin to a unit is the unit page's.

The tree destination supplies no unit-page callback: names have no click action.
Only the separate 44 dp chevron folds a row. A unit-page slice must provide its
navigation callback together with the actual page. Paging and ancestor scrolling
stay inside the tree. No unbuilt unit tab is shown.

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

The reusable `MessageComposer` is attached to the conversation by its host.
The host owns a `MessageComposition` and injected edit/submit callbacks. `begin()` freezes
the home, account, conversation, label and trimmed text; the field stays editable
during signing. Only a `KEPT` completion for that session and attempt clears the
unchanged draft revision. A newer edit stays, even if it returned to the submitted
text. Cancellation is silent; signing, retention and sign-in failures keep the
draft and use fixed words. The custody note is advisory and does not disable send.
The host reports the last draft write through `draftSaveFailed`. With nonempty
text, a failed write shows a quiet status under the field; Send stays available.
There is no retry action: the next edit attempts another write. A successful
write or an empty field hides the note. While shown, availability and signing
messages omit their claim that the draft was kept. This draft-write outcome is
independent of retaining a signed message before transmission.

The component receives app-owned signing, sending and persistence callbacks.
The host attempts draft persistence per home/account/org/team/agent without
gating Send on that write, retains the signed message before reporting `KEPT`,
and keeps sending/queued/refused/expired outcomes distinct. `KEPT` means
retained locally, never delivered. A locally stopped message offers retry of its
original signed document and discard. A node-refused or node-expired message
offers only returning its words to the field for a new explicit send. There is
no automatic re-signing and no added status while a kept message retries.

The app module's reusable `MessageDraftStore` persists exact editing text in the
private, backup-excluded `message-drafts` directory (see [data](../docs/data.md)).
A `read` returns a scoped generation/revision ticket. `write(ticket, text)`
returns the next ticket on success, null for a superseded ticket, or throws a
fixed `DraftUnavailable` for storage failure. Never log drafts or attach them to
failure reports. Clear a submitted draft only with its captured ticket; a newer
edit has a different revision even when it returns to the same text. Other
conversations do not invalidate the ticket.

`removeHome` atomically rotates the home marker before deleting all old-generation
conversation files, without reading corrupt contents. Reopening finishes cleanup.
Old tickets cannot resurrect it after a new sign-in.
All operations share a process-wide lock; multi-process writers are unsupported.
The host serializes draft writes, retains unsaved field text in memory,
retries after the next edit, and calls `removeHome` on disconnect. A stale ticket requires a fresh read and reconciliation, not an
automatic overwrite. The [bounded lifecycle model](../spec/android-drafts/README.md)
and JVM criteria cover this storage boundary.

A known stored record that cannot be read throws `DraftUnreadable`, carrying a
scoped recovery ticket without text. Only an explicit edit may call
`replaceUnreadable(ticket, text)`. It refuses a retired generation or a record
another edit has already repaired. If no record exists, `read` returns an
ordinary empty draft; a failed marker read is a generic storage failure, not proof of a draft.
The composer takes `draftUnreadable` separately from `draftSaveFailed`: its quiet
read notice appears only while the field is empty, disappears on typing, and is
cleared by the host after the first good write. It has no retry action and adds
no Send gate. The read/write notices never appear together; neither claims the
draft was restored. The host must retain the recovery ticket until a successful
replacement, and keep entered text in memory if writing fails.

`MessageDraftSession` connects a composition to `StoredDrafts` without performing
IO on the editor dispatcher. Keep the session on the main dispatcher across
navigation; close it when the admitted connection ends, and retire the home in
`MessageDraftStore` on disconnect. Closing cancels the worker but cannot interrupt
an atomic file operation already in progress. The generation check prevents
that operation from writing into a retired home.

The single worker coalesces pending edits and passes each successful write's
ticket to the next write. An opening read restores text only before the first
edit. A failed read retries on the next edit; an unreadable record uses its
replacement ticket. A stale ticket is terminal for this editor and never causes
a fresh read that might overwrite another edit or resurrect a discarded draft.
Storage failure keeps the field and ordinary Send validation; only a successful
write of the current revision clears the save-failure flag. `complete(KEPT)`
persists an empty draft only if no newer edit exists. The app host still needs
to supply the actual signed-message retention and send callbacks; this session
does not sign or send. Its ordering proof is in
[DraftEditor](../spec/android-drafts/editor/README.md).


### Durable signed messages

`talk/outbox` holds a separate `MessageStore`; it does not serialize messages as
decisions or drafts. The app factory uses `noBackupFilesDir/message-outbox`.
Each account document holds the exact signed messages, their public keys, agent
labels, and bounded scheduling fields (phase, attempt count, next time and HTTP
status). It contains the authored text inside the signed document, in plaintext
inside the app's private storage. It holds no private key, credential, write
token or node error text, and Android backup does not include the directory.

A successful compare-and-set write returns only after file sync, atomic rename
and directory sync. The host must obtain a ticket before signing, then retain
against that ticket before sending; a stale ticket returns no result and must
not be refreshed blindly. Every read and write verifies the signed message
through Rust and checks its account. A corrupt read is an explicit fixed error,
never an empty queue. Empty queues retain revision tombstones so delayed
completions cannot restore a discarded message. At most 50 messages and 4 MiB
fit per account; a failed write never authorizes an HTTP send. A failure after
rename has an indeterminate persistence outcome; reopening checks what is kept.
The host must reconcile that outcome before offering a fresh signature for the
same submission. Signature verification here is not device authorization: the
host must also check its current session and approved signing identity.

`removeHome` rotates the home's durable generation before removing all accounts'
files, including corrupt records. Reopening finishes obsolete-file cleanup;
old tickets cannot write into the new generation. The host must cancel and join
its workers before this operation and complete it before reconnecting. The store
cannot retract an HTTP request already sent. One app process owns the directory.

No age-based deletion occurs here: the delivery loop must stop automatic attempts
one hour after the signed time while keeping the stopped message for explicit
Send again or Discard. A retry must use the same document, never a new signature.
The delivery controller and sending host below use this store.
`spec/android-message-store` states the bounded lifecycle proof and assumptions.

### Message delivery lifecycle

`MessageDelivery` is a session-owned controller with injected authority, transport,
clock and dispatcher. Construct it with a verified store snapshot before signing;
keep that controller through the biometric operation, and call `keep` before any
`advance`. Its mutex serializes queue mutations and delivery. It rejects a changed
home generation or account revision instead of adopting another writer's state.
One host worker owns it; the host cancels and joins that worker before disconnect
retires the home. Already dispatched HTTP cannot be recalled.

Automatic retries preserve the exact document and use 5 s, 15 s, 60 s, then 300 s
backoff, honoring a larger Retry-After up to one hour. They stop one hour after the
signed time and retain the row. `retry` sends a locally stopped document once;
refused and unexpected rows do not enter that path. Returning their text to the
composer as a new draft is a separate user action. A sign-in outcome pauses the
queue across reopening. `signedIn` is called only after fresh admission to the
same home/account; it resumes live signatures, leaving expired ones stopped.

Every attempt checks authority and the durable revision again before POST. A
transport failure during that authority read also schedules retry without POST;
expired admission pauses, and a malformed answer retains an unexpected row. An
accepted result removes just its row. Failed retention never sends. A write that
throws after rename is reconciled only when a fresh read confirms the exact
intended contents in the same generation; any other failure disables this
controller. Reopening and reconciling precedes offering another signature.
Cancellation propagates; no late completion writes after session closure.

The host calls `advance` once per wake and uses `wakeAt` for its next timer. An
authority callback returning false means the current signing identity is not
authorized; it needs a host enrollment/admission event, not a tight loop on a
due timestamp. Transport and sign-in exceptions use the scheduled outcomes above. The controller owns no detached worker and changes no
screen words. `HostMessages` owns admission wakeups and the screen actions below.
`spec/android-message-delivery` maps the bounded safety proof to these operations.

### Admitted conversation calls

The app's conversation views depend on the `Conversations` port, not a captured
HTTP client. `AdmittedHomeNode` exposes that port after checking the admitted
account. Its metadata is a snapshot for rendering without I/O; every operation
resolves the current delegate, checks its account and owner access, and checks
the lease and delegate again before invoking the client and before accepting the
result. These checks are the dispatch and completion acceptance points; a later
renewal cannot recall an already authorized HTTP operation.
Reopen the view to refresh displayed capability metadata. The underlying client
still gates each operation on its freshly read capabilities.

A typed message sign-in outcome, an unauthorized read or an Access redirect
expires only the credential used for that call. A 403/404 read keeps its quiet
conversation behavior; ordinary refused/retryable message outcomes do not sign
out the owner. A stale call cannot expire a replacement credential. The port
creates no browser window: the host's explicit sign-in flow supplies renewal.
No credentials or authored text are copied into the proxy or its errors.
`spec/android-talk-admission` states the bounded concurrency proof. The sending
host uses this same port. Disconnect inspection and retirement are described below.


### Disconnect consequences

`DisconnectSnapshot` describes all accounts' decisions, kept messages and drafts
for the home being left. Message and draft identities are required arguments:
callers must supply a read result, never an implicit empty set. Null identities
mean unreadable, never zero; its opaque
revision can include store generations and draft contents. The inspector must
provide immutable sets and serialize the callback with session invalidation and
delivery. The guard leaves without a prompt only when every category is verified
empty, and otherwise rechecks the exact snapshot after consent. Cancellation or a
new inspection invalidates the old callback. `spec/android-disconnect` bounds the
concurrency proof.

The confirmation names only the categories that will be lost, in decision,
message, draft order. Known message counts use Android catalog plurals; an
unreadable store names no number. Long combined consequences scroll while both
actions remain visible. Expired sign-in does not open this destructive prompt.
These Android-only words describe deliberate home retirement, not the web's
sign-out operation. The host supplies the message and draft snapshots and retires
both stores as described below after joining composer and delivery workers.


### Home-wide talk discard

The app host owns the message and draft stores even before opening a conversation.
Each store's `inspectHome` validates every current-generation file for the home,
across all accounts. Message identities include their account file; drafts include
their conversation file. Empty tombstones do not add a loss. Revisions include
all record revisions, so a same-count edit requires a new confirmation. Unreadable
storage is an unknown category, never zero. Missing generation metadata alongside
draft files is unreadable; inspection must not erase them to invent emptiness.

Confirmed departure invalidates the session, joins its old operations, then calls
both stores' `removeHome` through `HostTalkStorage`. Cleanup failure leaves the
home pending and prevents admission until cleanup succeeds. The setup screen
says the app is disconnected and discard is unfinished; Connect retries it. An
expired sign-in does not retire talk storage. The real-file tests verify that
both accounts' signed messages and drafts are gone after disconnect, another
home remains, and old write tickets cannot restore discarded data.

The host serializes composer and delivery writes with inspection and joins
its jobs before retirement. The home retirement journal is durable. Before removing credentials, messages or
drafts, it records the canonical home origin in the private,
backup-excluded `talk-retirements/<sha256-of-origin>.pending` file. The file holds
no account, key, message or draft. After both stores and the credential finish
deletion, the intent is removed. Every connection first replays all
pending homes, including after a process restart; a bad journal blocks admission
with the same discard-unfinished status. Marker writes, renames and deletions are
synchronized. An intent that could not be written starts no destructive operation;
a process death before that durable commit point cannot be recovered. Each store's
own generation marker also completes its interrupted cleanup on reopen.
The restart criteria reopen fresh store and host objects over the same real files;
the state model checks recovery between the two removals. They assume one app
process and a filesystem honoring atomic rename and synchronization.


### Sending from a conversation

`AgencyApplication` owns one `HostModel` across Activity instances. Each admitted
connection owns one `HostMessages` job and its editors; navigation does not discard
drafts or create another sender. All store operations share `HostTalkStorage`'s
mutex with the disconnect inspection. `close` cancels signing, delivery and draft
workers, and the host joins that job before recording retirement intent. A blocking
file write may complete during cancellation, but cannot run after retirement.
An unsaved edit makes the draft loss count unknown; every edit revision invalidates
a confirmation even when its text returns to a previous value.

`NodeMessageHostPort` checks account, owner access, org membership and the exact
approved device key before signing and before each POST. The prompt shows the
signed recipient, org/team ids and frozen text. Draft edits remain available while
signing. Only durable retention clears the matching submitted revision and wakes
delivery; a newer edit remains. A renewed sign-in resumes the same document only
after a fresh read for the same home/account. Restored documents are not signed again.

A queue that cannot be read stops sending and offers Read again without deleting
its data; the conversation and draft editor remain usable. It never shows an
empty-conversation claim while the local queue is unknown. Draft write failures
remain independent, and remove the claim that entered text is kept.
An unexpected POST result stays retained with no automatic retry. Read again
settles it only when the conversation contains its exact id and text. Send again
moves its text to the field and discards the old document; only another explicit
Send signs a new message. Discard removes the retained document. No node error
text is displayed. Stopped, refused and expired rows use their separate actions;
ordinary queued/retrying rows add no status line or delivery claim.

The shutdown test lets real draft I/O finish after cancellation and checks that
retirement waits. JVM signing tests use software keys, not a biometric sensor.
The lifecycle model assumes one app process and atomic durable file operations;
it cannot retract a dispatched HTTP request or prove hardware/filesystem behavior.

## Voice input text boundary

`spokenInto` converts final recognition words into an immutable field edit and a
UTF-16 cursor. It follows the web composer's insertion rules: trim ECMAScript
whitespace, insert at the bounded cursor without replacing either side, add a
joining space in English only, and leave the field untouched for blank words.
It does not truncate a long result; the message composer keeps its existing
4,000-scalar validation. Recognized text is literal, including markup or words
that look like commands.

The function has no recognizer, storage, signer or sender. The voice host must
keep interim guesses separate and pass only final results from the current
visible conversation. Permission, recognition-service consent, settings and
microphone UI are not enabled by this boundary.

The composer's [shared field editor](inbox/src/main/kotlin/agency/android/talk/composer/README.md)
binds final text to the current field and cursor without signing or sending it.

`TextRecognitionListener` projects Android callbacks into text and fixed event
categories. It drops callbacks when the caller's current-session predicate is
false and ignores audio buffers without reading or retaining them. Partial text
is distinct from final text; only the latter can enter the draft. The listener
does not own a recognizer or request permission. Its caller must serialize lease
changes with callbacks and invalidate the lease before aborting recognition.

`VoiceAudioPrivacyTest` drives the real listener repeatedly with 32-byte and
1-MiB buffers before, between and after text callbacks. It observes draft,
message, retirement and settings stores, files, logs, outbound calls and direct
listener fields/containers. Final text enters the draft; explicit Send alone
signs and posts it. This bounded test does not inspect a recognition service's
memory or prove its network behavior. A source guard separately excludes audio
recording and file/database writers from the callback package.

`VoiceCapture` and `AndroidVoiceFactory` own one explicitly selected recognizer.
Creation requires a press plus enabled/consent/permission/visibility gates. A
changed target or a stopped capture cannot update the draft. The lifecycle's
[bounds and caller contract](../spec/android-voice/README.md) include cleanup
before final-text delivery. The manifest declares microphone permission and
recognition-service visibility. The host connects the microphone, permission
launcher, settings pane and shared editor; both Send paths stop capture first.

`VoiceSettingsPane` is the reusable voice-only settings content: enabled state,
spoken language, an explicit local/service choice and service consent for each
language. Availability never changes a choice; an unavailable chosen mode stays
selected and has its own quiet explanation. Both languages default to local. The approved
Android consent states that a service may send audio away and the app may be
handed buffers, but ignores them; only message text reaches the home node on
Send. The catalog binds shared words to the web and pins the Android sentences.

`VoicePreferences` is one serialized owner for app-wide choices; it has no
microphone-permission or recognition API. A failed write retains the choice in
that owner only. Missing, unreadable and invalid records grant no consent.
`FileVoiceChoiceStore`, in the settings package outside the audio callbacks,
keeps a versioned record in `voice-choices` (enabled, optional language, two
consent bits, mode bits and the package agreed for each language). Unbound
five/seven-byte records never authorize a service. Package-bound records are at
most 519 ASCII bytes; a 520-byte read rejects oversized data. File sync precedes
atomic replacement. Interrupted temporary files are never read.
These are convenience preferences: loss of a replacement on power failure can
restore a previously kept choice. The host must provide a private no-backup
directory and serialize changes; `AgencyApplication` supplies that single owner.
Permission, visibility and an explicit microphone press remain independent
requirements. See [voice host boundaries](app/src/main/kotlin/agency/android/app/talk/voice/README.md).
