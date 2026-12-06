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
boundary. Unknown fields are ignored. Goals, KPI data, unit tabs, screen loading
states and navigation belong to their own slices.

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
write-token response. Redirects are not followed. The list and conversation
screens, including debounce and visibility tracking, are separate slices; message
composition and sending are not provided by this boundary.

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
