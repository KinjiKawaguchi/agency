# Android client boundary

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
- `NodeClient.heldApprovals()` is the owner's approval of a held root change, and is none unless the node
  lists `heldApprovals` or `/api/me` gives `rootApprovals` as a list (a node from before the name gives only
  the list, an older one neither; a guest never has it).
  `terms` reads `GET /api/orgs/<org>/root-changes/<id>/approval` and `approve` sends the signed approval to
  `POST .../approve`, once, with the write token as every account write. Both texts are passed as they are:
  the signing library reads the terms and makes the approval, and this client reads neither. The handle is
  the node's, 1 to 64 characters of `A-Za-z0-9_-`. A 401 from `approve` is the node's refusal of an
  approval that does not hold, not a sign-in that ended; the answer's version is a whole number above zero
  or the send is not known.
- `Me.teamNodes` is the owner's team nodes that were silent for 24 hours, read from `teamNodeNotices` of `/api/me`
  whole or not at all: null, and never an empty list, when the node leaves it out (an older one), when an entry cannot be
  read, and for a guest. A list that cannot be read never fails the inbox.
- A library a request's page names is read from the home node as bytes (`NodeTransport.bytes`,
  beside the text read and sharing none of its decoding): `GET /api/page-libs?url=<address>`, with the
  client headers and the admission credential, redirects refused, `Accept: application/octet-stream`, and a body past
  4 MiB a failure and never a shorter body. A transport that does not read bytes refuses. The address goes into one
  encoded query value, so it names no other path or origin. Only a node that lists `requestPages` has the client
  (`NodeClient.pageLibraries()`); an answer other than 200 is no library. The protocol lets a guest read the libraries of its own page; the app gives a guest none (`HostModel` provides no reader to a guest), the stricter side.
- The transport sends a write (POST, PUT or DELETE) only to a method and a path that
  `WRITE_ROUTES` lists: the writes of the app, each path matched as a whole (no
  query, extra segment, escape or dot segment). A POST and a PUT carry a body, a DELETE
  and a GET none. A request that is not on the list, or whose path names another origin,
  fails with `INVALID_INPUT` before a connection is opened, so a write client that is
  added has its line in the list or sends nothing. Each client checks its own path
  as well; the list is the rule at the one place every write goes through.
- The module does not persist admission credentials. The sign-in exchange below
  is separate from enrollment. Tests use a disposable loopback fixture node and public pairing data.
  Software key generation and a production fallback are absent.

## Organization tree reads

`NodeClient.organizations()` checks discovery and the admitted account, then returns
an `OrganizationClient` scoped to that session. Call it and its blocking `chart(org)`
reads on the I/O dispatcher; recreate it when admission changes. It lists every
organization from `/api/me` and reads only the selected organization's home-node
`/api/orgs/<org>/chart`. Team node addresses are metadata, never fetch destinations.
Guests and unlisted organizations send no chart request. `orgChart` is required.

Only shape 2 is drawable. `ChartRead` distinguishes a ready chart (including a real
empty tree), unsupported shape/capability, denied access, and a failed read. A 403
or 404 stops further reads of that organization for this reader's session; another
organization remains readable. Other failures can be retried explicitly and carry
only a fixed failure kind, never the node's response text. Admission failures from
initial discovery/account reads follow the existing `NodeFailure` boundary.

The reader preserves parent-first unit and member order, optional counts and roles,
and the node's references; it does not infer membership, permissions or totals.
Missing optional values stay absent. Malformed tree fields or unresolved references
reject the entire chart. Counts must be exact nonnegative signed 64-bit integers;
version and shape must be positive. Display labels use the shared printable-label
boundary. Unknown fields are ignored. The chart also carries the KPIs that a target
names (`kpis`) and each unit's own targets (`units[].targets`): a target is a decimal text in
its one form and a real calendar day, it names a KPI the chart lists, and a unit has one per
KPI, or the whole chart is rejected. Both are absent when there is none, and a node older
than the fields says none. The KPIs' numbers are not in the chart (see Outcomes reads). Unit tabs, screen
loading states and navigation belong to their own slices.

## Conversation reads, search and read marks

`NodeClient.conversations()` reads discovery and the admitted account, then supplies
a `ConversationClient` for that session. Recreate it on reconnect or account change.
All calls are blocking and belong on the host's I/O dispatcher. `available` requires
an owner and `agentMessages`; guests cannot read conversations or send their writes.
`canSearch` and `canMarkRead` additionally require `conversationSearch` and
`conversationUnread` respectively. Unsupported operations fail before the API call.

`list` and `conversation` retain the node's list order, unavailable teams, optional
last line, read time and unread count. Absence never becomes zero or an empty list.
Search sends the exact validated query only in the POST body, with the existing
session write token. It never filters entries locally. An agent matching only by
name or team has no hit. Unknown entry kinds stay inert; held replies expose no text.

A composer signs `messageText(raw)` (trimmed with the node's whitespace set) and
calls `messageTextProblem(raw)` before it signs: it refuses an empty text, more than
4,000 code points, a control character other than a line feed or a tab, a hidden
character, and a surrogate that is not half of a pair, which it shows with the talk
catalog's `composer.hidden`. The rule is pinned by `testdata/conversation-text.json`
and `testdata/message-text-surrogates.json`, the files the web and the node read.

`markRead` is an explicit operation, never a side effect of fetching a conversation.
The screen must call it only after the named entry has actually been visible. Its
answer is the node's unread count; neither read marks nor counts are worked out or
persisted on this client. A read on another client is reflected by the next list
read. The host must reject stale completions after selection or session changes.

HTTP failures retain only their status, allowing quiet handling of a 403, sign-in,
not-found and retry states without exposing the node's error text. A 403 must stop
the screen's reads and writes until fresh admission; it is not an empty answer.
The only automatic retry is one fresh-session retry for the node's exact stale
write-token response. Redirects are not followed. List rendering, debounce and
visibility tracking belong to the screen; these API methods perform no signing
or local message retention.

`checkedMessageText` validates the exact text presented for a message signature:
1–4,000 Unicode scalar values, not only Unicode whitespace, with line feeds and
tabs permitted. Other controls, hidden characters and unpaired surrogates are
refused. It shares the label reader's hidden-character and exact flag-sequence
rules. Accepted text is returned unchanged; draft trimming belongs before this
boundary, and display sanitization must never supply the signed text. Failures
contain only `INVALID_INPUT`, never the authored words. This validator performs
no signing, storage or API call.

## Sending a retained message

`ConversationClient.send` posts a `SignedMessageSubmission` to the selected home
node's `/api/orgs/<org>/teams/<team>/messages`. It requires owner admission,
`agentMessages`, and the document's account to match that session. The route comes
from the signed body; the complete document is wrapped as `message` without
re-encoding it. The input is bounded to 64 KiB UTF-8 and checks its routing shape;
it is **not** a signature verifier. The host must first verify the document
through Rust, bind it to the admitted home and retain it durably.

Every 2xx is `Accepted`, regardless of its body or future outcome names. A 3xx or
the node's exact expired-sign-in 401 sentence is `SignInRequired`; the document
must stay queued until renewed admission. Other 4xx are `Refused`, except 408,
425 and 429, which retry along with 5xx and transport failures. An unreadable
session or unexpected status remains `Unexpected`; it does not claim a refusal
or receipt. Outcomes carry no authored words, node reasons or response bodies.

The shared transport preserves only a valid delta-seconds `Retry-After` hint,
capped at one hour; HTTP-date and malformed hints are ignored. Retrying callers
combine that hint with their backoff. The only immediate retry is the existing
single stale-write-token renewal, sending identical bytes. Redirects are not
followed. Scheduling, one-hour stopping, durable queue retirement, discard and
host lifecycle handling are separate from this blocking API operation. No input
or response from this operation goes to metrics, storage or failure reports.

## Message signatures

`MessageSigner` freezes the selected home/account/conversation, recipient, text,
id, timestamp and optional reply before opening Android's strong-biometric prompt.
The prompt names the exact recipient in the signed `to` and shows the complete
checked text using the existing message-field words. Its subtitle is the signed
`org / team` identifiers in both languages. Independent display names cannot
replace the recipient or that scope. It shares the decision signer's platform callback,
cancellation and key checks. There is no credential fallback or key creation.
Only the exact authorized `Signature` may complete; the existing DER conversion
normalizes P-256 to low-s, and Rust verifies the document before it is returned.

The caller must change `SigningContext.session` on reconnect, even for the same
home/account, and run session changes and signing on the same dispatcher. The
signer checks connection/cancellation and the enrolled key before and after the
prompt, and checks them again before returning. Subsequent editor changes cannot
change the signed message. Fixed failures expose neither authored words nor
platform exceptions. A completed signature is not a delivery result: the host
must check its session again, retain the signed document durably, and only then
attempt sending. The sending host below enforces this ordering.

The bounded [signing lifecycle model](../spec/android-signing/README.md) covers
editing, cancellation, replaced contexts/keys and duplicate or substituted
callbacks. JVM criteria use real Rust completion and capture the actual Android
prompt's en/ja copy and security settings; they do not exercise biometric hardware.

## Sign-in code exchange

`SignInExchange` implements the code/verifier part of [App sign-in](../docs/protocol.md#app-sign-in).
The platform caller must verify the selected HTTPS host's App Link for this app
before `begin` and supply that check as `isVerifiedAppLink`. A matching hostname
or a declared intent filter alone is not verification. No custom-scheme fallback
is offered. Browser launch, verified host configuration, protected credential
persistence and production admission wiring are separate; release admission still
refuses connections.

Each attempt makes two independent 256-bit random values, keeps the verifier in
memory and sends only its SHA-256 challenge, state and `via=link` to the browser.
The callback must have the original origin, exact `/app/callback` path, no query
or user information, and exactly one code and matching state in its fragment.
Only one callback can redeem; invalid callbacks cannot cancel a valid attempt.
Redemption posts just code and verifier to that origin's `/app/redeem`, without
admission headers, a write token, redirects or automatic retries. Any failure
consumes the attempt; start a new sign-in. Unknown ordinary response fields are
ignored, but the credential must be a nonempty printable ASCII header value of
at most 16,384 characters. The node, not the app, verifies the JWT's identity.

Call blocking `complete` on the I/O dispatcher. `cancel`, a replacement attempt,
and the ten-minute browser-interaction deadline prevent an in-flight completion
from returning a credential. This local deadline is separate from the node's
60-second code lifetime. Pending data is cleared on completion, cancellation,
replacement or observed expiry; the host must cancel when leaving sign-in and
must not persist attempts. Diagnostic strings and failures omit secret values.
Never log callback URLs, redemption bodies or `SignInCredential.token`.

The result binds the credential to its original `NodeAddress`. Before keeping it
or admitting a session, the host must still check that the selected home node and
sign-in operation are current, then read the admitted account. Resume a kept
decision only for the same node/account after fresh admission and signing checks.
Cancellation cannot retract a result already delivered to the host.

## Authenticated decision signing

The app's `signing` component prepares an answer or judge through the Rust facade
before opening the framework `BiometricPrompt`. It retains the immutable prepared
object, signs its exact UTF-8 bytes once with `SHA256withECDSA` (no prehash), checks
the DER integers, and asks Rust to verify and complete the document. Short integers
are left-padded and necessary sign padding is removed. Before completion, a high
`s` is normalized to `n - s`; every completed signature has low-s. Malformed encodings and scalars outside the P-256 order are refused.

`androidSigningKeys` can only use an existing scoped key. Enrollment and signing
share the actual KeyInfo policy check; signing compares the certificate with both
the public-key journal and the selected identity before and after authentication.
The prompt permits only strong biometrics, requires confirmation, and binds the
result to the same Signature CryptoObject. Its subtitle shows the request title;
its description shows the selected option or that only a comment is sent, using
the inbox confirmation words. Both are made printable and frozen before the
prompt from the same request/response pair. A mismatched request, target or unknown
choice is refused rather than shown as a comment. Cancellation, a changed context or key,
a missing/different CryptoObject, and failed signing or verification produce no
document. Platform exception details are not exposed.

A future host integration must supply the selected org's registered device id,
public key, home node/account scope and a session id that changes on reconnect.
It must keep `current` synchronized with admission, pairing and selected-org state,
cancel the signing coroutine when leaving that context, and serialize signing and
context changes on the UI dispatcher. The decision supplies a fresh random 32-digit
lowercase hex envelope id and a UTC timestamp. The boundary normalizes comment
whitespace before preparation; it never edits the frozen signed text afterward.
The host must durably retain the completed document before any delivery, and retry
that same document. Signing, persistence and delivery are not wired into the host
in this slice. Tests use software keys and a captured platform prompt invocation;
they do not establish hardware custody or exercise a real biometric sensor.
