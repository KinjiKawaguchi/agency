# Desktop Client API reads

This unpublished crate prepares the production inbox's read boundary. It has no GPUI dependency, device key, signing code or write route; of the sign-in, it holds the values and the loopback listener (below). The disposable inbox executable does not use it yet; app wiring and translated update notices are the next part of the first inbox slice.

`ReadClient::inbox` reads `/api/about`, checks the Client API range and the matching Windows or Linux `oldestApp` floor, and then reads `/api/me` and each listed team's view. An understood incompatibility returns `UpdateApp` or `UpdateNode` before any inbox read. A request keeps its `explanation` only when `/api/about` lists `richRequests`, as the web draws it only then; from any other node, or one without `/api/about`, the request is its `context`. The app maps these outcomes to the update notice from the glossary, before showing the inbox. Diagnostic error text is not a translation catalog.

`ClientIdentity::current` takes the calling app's package version and optional numeric build. The platform comes from the compilation target. Each HTTP read carries both `x-agency-client` and `x-agency-client-api`. Version comparison follows the Apple app: numeric components, missing components as zero, and no inferred update requirement for absent or unrecognized discovery fields. A missing `/api/about` (404) is tolerated; admission failures, malformed JSON and other HTTP errors remain failures.

## Admission boundary

`ReadTransport` is the replaceable admission/HTTP boundary. `DevelopmentTransport` is only for disposable test nodes: literal `127.0.0.1` or `[::1]`, HTTP, explicit ports 4700–4799, no credentials, no proxy and no redirects. Responses are bounded to 4 MiB, with ten-second connection and whole-response deadlines. The app runs these blocking reads off the UI thread.

`SignedInTransport` reads a home node with the token its sign-in handed over (protocol, "App sign-in"). It is made for one `NodeOrigin` (`https`, or `http` on a loopback host for a disposable node; no user, path, query or fragment), the same rule `AccountKey` keeps, and sends the token only to it, in `cf-access-token`. It shares the development transport's limits and identity headers. It never follows a redirect: a 3xx is `Error::Redirect`, which behind Access means the token is no longer accepted. A `Token` is 1 to 16 KiB of visible ASCII without space; it is never shown by `Debug`, and its header value is marked sensitive. A system proxy is used for a remote node and never for a local one. Getting the token is the loopback sign-in (below); keeping it in the system's store is a separate part. This crate neither implements the Apple callback flow nor reads a live node or credential store by default.

## Sign-in

The desktop signs in as the protocol's "App sign-in" says for `via=loopback` (RFC 8252). `SignInStart` makes a 256-bit state and a 256-bit verifier, written as 43 base64url characters and never shown by `Debug`. Its handoff URL carries exactly `state`, `challenge` (the unpadded base64url SHA-256 of the verifier), `via=loopback` and `port`, in that order; the verifier is never in it. `Loopback` binds `127.0.0.1` only, on a port the system picks. It takes one `GET /callback?code=…&state=…` whose state is this sign-in's (compared in constant time), answers it with the page the app gives, and returns the code. Another path, method, state or code shape is answered 404 and the wait goes on. With no callback within the given wait it ends, and the listener is closed either way. No error carries a state, verifier, code or port. Redeeming the code, keeping the token and the screens are the next parts of #2139.

## Inbox boundary

Reads decode the shared public Client API fixtures. The node's `mine` and `waitingOnViewer` lists determine the inbox and its waiting count. Request identity includes org, team and request; labels are not keys. Unknown request kinds and source kinds are retained without granting deciding permission or asserting freshness. Replica kind, fetch/attempt timestamps and error stay alongside its kept view.

Any presence of `guest`, including null or an unknown shape, removes owner-only root changes before decoding. Required arrays and views never default to a successful empty result. Duplicate identities, mismatched org/team answers and incomplete reads fail. The app keeps its last successful snapshot separately when refresh fails; these results do not overwrite it with empty data.

## Verification

Build and test this desktop workspace only in hosted Linux and Windows CI. Tests read `testdata/client` and `testdata/about.sample.json`, exercise every header and startup gate, and use owned loopback fixture servers in the test port range. Servers stop when their tests finish; no data directory or credentials are needed.

`ci/client_mutants.py` removes or changes the startup gate, API/floor checks, identity headers, redirect/deadline/size/port limits, team identity, viewer filtering, guest suppression, required arrays and replica metadata, and the sign-in's random values, challenge, hidden `Debug`, bound address, callback path, method, state and code checks and its bounded wait. CI requires the corresponding named test assertion to fail and retains each log. These checks establish the read boundary, not a completed inbox screen or native IME/accessibility qualification.
