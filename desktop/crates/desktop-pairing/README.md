# desktop-pairing

The home node as pairing sees it (`DeviceNode` of `desktop-decide`), over the Client API: `HttpDeviceNode` wraps a signed-in `desktop_client::ReadClient`. Its `KeyScope` (home node and account) is the one the client's token was kept for (`KeptFor`, which the stored transport implements): no caller gives it, so a request cannot go out under a pair the token is not for.

- `ask` posts the `DeviceRequestInput` to `POST /api/devices/requests` as it serializes, and gives the key and the device id the node kept (`AskedFor`), or the failure pairing tells: the sign-in is gone, a removed device's key is never added again (`KeyRevoked`, which the app answers with a new key), a refusal, unreachable, or an answer that cannot be read.
- `devices` reads `GET /api/devices` into the keys each org lists (`Listing`). A key of a kind this app cannot read is left out, because it can never be the app's own; an org that is no identifier makes the list unreadable.

Only keys and one device id leave the node's answers, so a field a newer node adds changes nothing, and a value that cannot be read is a failure and never a stand-in. The adapter holds no key and signs nothing; what "added" means is decided in `desktop-decide` (P10).

`Screen` is what the screen where this app asks to be added shows, without its window: the name asked under (`name_problem`, the protocol's rule for a device's label), the request, the wait with the key's own pairing code, "added" only when the node lists that key in the org it waits for (`Screen::awaiting`) or, where it waits for none, in any, the orgs it still waits for (`Screen::awaited_orgs`), a request that is asked again (`Screen::after_asking`), a request that the node no longer holds open (`Screen::Ended`), and why a request did not go (`Failure`). The window draws what it says; `tests/screen.rs` checks it, and its deciding lines have hand mutants in `ci/decide_mutants.py` (`screen-*`).

`tests/http_node.rs` runs it over a transport that answers as set. Its deciding lines have hand mutants in `ci/decide_mutants.py` (`http-*`).
