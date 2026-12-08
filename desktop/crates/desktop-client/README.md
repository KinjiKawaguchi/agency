# Desktop Client API reads

This unpublished crate prepares the production inbox's read boundary. It has no GPUI dependency, device key or signing code, and two write routes, both of talk (below); of the sign-in, it holds the whole flow up to a kept token (below), with the browser and the secret store behind ports. The app does not call it yet: the operating system's secret store and the screens are the next parts of #2139.

`ReadClient::inbox` reads `/api/about`, checks the Client API range and the matching Windows or Linux `oldestApp` floor, and then reads `/api/me` and each listed team's view. An understood incompatibility returns `UpdateApp` or `UpdateNode` before any inbox read. A request keeps its `explanation` only when `/api/about` lists `richRequests`, as the web draws it only then; from any other node, or one without `/api/about`, the request is its `context`. The app maps these outcomes to the update notice from the glossary, before showing the inbox. Diagnostic error text is not a translation catalog.

`ClientIdentity::current` takes the calling app's package version and optional numeric build. The platform comes from the compilation target. Each HTTP read carries both `x-agency-client` and `x-agency-client-api`. Version comparison follows the Apple app: numeric components, missing components as zero, and no inferred update requirement for absent or unrecognized discovery fields. A missing `/api/about` (404) is tolerated; admission failures, malformed JSON and other HTTP errors remain failures.

## Admission boundary

`ReadTransport` is the replaceable admission/HTTP boundary. `DevelopmentTransport` is only for disposable test nodes: literal `127.0.0.1` or `[::1]`, HTTP, explicit ports 4700–4799, no credentials, no proxy and no redirects. Responses are bounded to 4 MiB, with ten-second connection and whole-response deadlines. The app runs these blocking reads off the UI thread.

`SignedInTransport` reads a home node with the token its sign-in handed over (protocol, "App sign-in"). It is made for one `NodeOrigin` (`https`, or `http` on a loopback host for a disposable node; no user, path, query or fragment), the same rule `AccountKey` keeps, and sends the token only to it, in `cf-access-token`. It shares the development transport's limits and identity headers. It never follows a redirect: a 3xx is `Error::Redirect`, which behind Access means the token is no longer accepted. A `Token` is 1 to 16 KiB of visible ASCII without space; it is never shown by `Debug`, and its header value is marked sensitive. A system proxy is used for a remote node and never for a local one. Getting the token is the loopback sign-in (below); keeping it in the system's store is a separate part. This crate neither implements the Apple callback flow nor reads a live node or credential store by default.

## Sign-in

The desktop signs in as the protocol's "App sign-in" says for `via=loopback` (RFC 8252). `SignInStart` makes a 256-bit state and a 256-bit verifier, written as 43 base64url characters and never shown by `Debug`. Its handoff URL carries exactly `state`, `challenge` (the unpadded base64url SHA-256 of the verifier), `via=loopback` and `port`, in that order; the verifier is never in it. `Loopback` binds `127.0.0.1` only, on a port the system picks. It takes one `GET /callback?code=…&state=…` whose state is this sign-in's (compared in constant time), answers it with the page the app gives, and returns the code. Another path, method, state or code shape is answered 404 and the wait goes on. With no callback within the given wait it ends, and the listener is closed either way. No error carries a state, verifier, code or port.

`sign_in` is the one flow that joins the parts, and it runs them in this order:

1. The store is asked (`TokenStore::check`) before anything else. Without one there is no sign-in (`NoSecretStore`): no request to the node, no browser, and never a file in the store's place.
2. The listener is bound and the node is asked once for the handoff, with no redirect followed. A 400 that names `access.allowLoopbackSignIn` is a node that does not sign the desktop app in (`NotSetUp`), told before the browser opens; any other answer, or none, is left to the browser, because behind Access the app cannot read the node's page.
3. `waiting` is told the port, and the `Browser` port opens the handoff. The person compares the port with the node's page.
4. The callback's code is redeemed with `POST /app/redeem`: exactly `code` and `verifier`, no token and no identity header, no redirect followed, an answer bounded to 32 KiB. A 400 (unknown, used, expired code or another verifier: the node does not say which) is `Refused`, a 404 `NotSetUp`, a 429 `TooManyTries`, a redirect `Redirected`, and anything else `BadAnswer`.
5. The token is read once, on `/api/me`, for the account it belongs to, and kept under that node and account (`TokenKey`). A store that cannot keep it ends the sign-in with nothing kept.

`StoredTransport` reads with a kept token for one key. A key whose node is not the origin it is opened for gets no token, and the store is not even asked. When `/api/me` answers for an account other than the key's, the token is discarded and the answer is not handed on (`Error::WrongAccount`), whether or not the store could forget it. No token kept is signed out, and a store that fails is its own error.

`TokenStore::account_of` says which account was last kept for a node, so a later start knows which key to open without asking the person again. `CredentialStore` keeps it as a second platform entry named for the node (an account's identifier, which is not a secret), written after the token and taken back with it if it cannot be kept, and forgotten with the token that it points at and with no other. A pointer that is not a valid account for the node is a store that fails, never an account handed out.

`SignInSettings::cancel` is a `Cancel` the person's "cancel" is asked through. The wait for the browser looks at it before every accept, so a callback already queued after the ask is not taken; the sign-in ends with `SignInError::Cancelled`, redeems nothing and keeps nothing, and the port is closed.

The token leaves the app only in `cf-access-token` and the verifier only in the redeem's body: `tests/sign_in_secrets.rs` checks that over generated tokens, in the URL the browser opens, every request line, the other requests and everything the flow shows. `CredentialStore` is the `TokenStore` over the platform's own credential store (the Windows credential manager, the Linux Secret Service), which sits behind the `Credentials` port: a node and an account each have their own entry, named from both, with the account as the stored user name and the token only as the secret. An entry under that name that is not this account's, or whose secret is not a token, is not handed out. `check` only reads a name nothing is kept under. A sandboxed Linux process (Flatpak or Snap), where the platform's library keeps its secrets in a file of the application's own, has no store at all: every call is `Unavailable` and the platform is never asked. The platform itself is reached from the app, which owns the main thread GPUI's credential calls need.

## Inbox boundary

Reads decode the shared public Client API fixtures. The node's `mine` and `waitingOnViewer` lists determine the inbox and its waiting count. Request identity includes org, team and request; labels are not keys. Unknown request kinds and source kinds are retained without granting deciding permission or asserting freshness. Replica kind, fetch/attempt timestamps and error stay alongside its kept view.

Any presence of `guest`, including null or an unknown shape, removes owner-only root changes before decoding. Required arrays and views never default to a successful empty result. Duplicate identities, mismatched org/team answers and incomplete reads fail. The app keeps its last successful snapshot separately when refresh fails; these results do not overwrite it with empty data.

## Verification

Build and test this desktop workspace only in hosted Linux and Windows CI. Tests read `testdata/client` and `testdata/about.sample.json`, exercise every header and startup gate, and use owned loopback fixture servers in the test port range. Servers stop when their tests finish; no data directory or credentials are needed.

`ci/client_mutants.py` removes or changes the startup gate, API/floor checks, identity headers, redirect/deadline/size/port limits, team identity, viewer filtering, guest suppression, required arrays and replica metadata, and the sign-in's random values, challenge, hidden `Debug`, bound address, callback path, method, state and code checks and its bounded wait. CI requires the corresponding named test assertion to fail and retains each log. These checks establish the read boundary, not a completed inbox screen or native IME/accessibility qualification.

## Writes of talk

`ReadClient::post_message` posts a signed message and `ReadClient::mark_read` moves a conversation's read mark. Both go through `WriteTransport`, which every read transport also is: the same token, identity headers, deadline, refusal of a redirect and limit on the answer as a read. The body of a message is the bytes the caller gives, sent as they are: a node takes a copy as the same message only when it is the same bytes. Each answer is one case of its type, and an answer carries only the node's own words (made printable, cut to 300 characters), never a token, a key or the request's text.

| Status of a message's post | Answer |
| --- | --- |
| 202 `{"outcome":"queued"}`, 200 `{"outcome":"delivered"}` | `Taken`. Neither says the agent has read it. A success whose body does not agree with its status is `NotAnswering`: the message may have been kept. |
| 401 | Told apart by the `code` of the node's answer: `signInAgain` is `SignInGone`; `deviceNotListed` (a removed device, or one the account does not list) and `signatureDoesNotMatch` are `DeviceNotAccepted`, which a new sign-in does not mend. A 401 with no code (an older node) or one the app does not know is told by one read of `/api/me` with the same sign-in: it reads, so the device; it is refused or redirected, so the sign-in is gone; it cannot say, so `NotAnswering`. No other status costs a read. |
| a redirect | `SignInGone` (the access in front of the node asks to sign in). |
| 403 | `NotAccount`. |
| 503, 429 | `Busy`, with the whole seconds of `Retry-After` (at most an hour; a date is no wait). |
| 400, 404, 409, any other 4xx | `Refused`, with the node's reason when it gave one: that message is dead, whatever its id. |
| 5xx, no answer | `NotAnswering`. |

| Status of a read mark's post | Answer |
| --- | --- |
| 200 `{"unread":n}` | `Marked`; any other body is `Failed`. |
| 403 | `Refused`: the account's marks end. Only a 403. |
| 404 | `NotHeld`. |
| 401, a redirect | `SignInGone`: the sign-in only, nothing is refused. |
| anything else, no answer | `Failed`. |

The entry of a mark is one to 200 characters with no control character (what the node takes); another is `InvalidRequest` and nothing is posted.
