# Deciding with the app's key

This unpublished crate is the app's deciding model, with no platform code and no GPUI: the decision prepared from what the person reviewed, the one request the platform's key provider gets for it, and the signed document made only from a signature that verifies. `docs/desktop-signing.md` is the design it follows.

## The steps

`Deciding` holds one request's box and takes each step as a value: a step that does not apply to the current stage gives the state back unchanged.

1. `send` prepares the decision (`prepare`): the envelope from the request's `answerWith`, the person's words, and the option only when they decide. A comment never carries an option. The envelope is checked with the protocol's `Envelope::validate`, and its signed text is `agency-proto`'s `Signed::signing_text`. The prepared decision keeps the device (`Signer`) whose key signs it. Nothing of it, body, kind or key, changes after it is made.
2. The confirmation (`Confirmation::Ask`) shows it every time until the person chooses not to be asked. After they read a rewritten explanation, it shows whatever the setting says until they confirm a send: a cancel does not spend it.
3. `ask_presence` gives the one `SignRequest` of a prepared decision: the public key it was prepared for (the provider's key reference must match it), the SHA-256 of its signed text, taken once, and `silent` false. Any other stage gives none, so one send never asks the provider twice.
4. `answered` takes the provider's `Outcome`. `complete` makes the document only from a signature that, with its `s` made the low one, verifies over the prepared text with the kept public key of the device it was prepared for (`Signed::completed`); `answered` takes no other signer. A cancel, a silent context, a provider error, a lost key, bytes that are no signature and a signature that does not verify make no document; the box comes back with what was written, and nothing is retried.
5. `sending` gives the document once; `sent` empties the box only when the home node took it.

A read of the request may arrive at any step (`read`). A rewritten explanation holds the box (`Stage::Held`) and drops a decision not yet signed. The box stays held through later reads until the person reads the new explanation (`read_explanation`), or a read finds the one they read; during the check it marks the request so that whatever the provider answers, nothing is sent. A request that is no longer open stops a decision not yet signed. Once signed, a decision goes on as the person checked it; if the node does not take it and the explanation was rewritten meanwhile, the box comes back held.

The key provider is the `Provider` port: what the app signs with. The Windows adapter's key is a `RawKey`, a key the platform holds that nothing has accepted, and it becomes a `Provider` only as a `DeviceKey`, which `qualify` makes; the tests answer `Provider` with a recording fake that signs with a software key held only by the tests.

## Properties of #2138 this crate checks

| # | Property | Check |
| --- | --- | --- |
| P1 | Every signature follows one send by the person, for that prepared body, never silently or twice. | `tests/presence.rs` with the recording fake provider; a property test over any order of steps. The lifecycle is the TLA+ model `spec/desktop-deciding/Deciding.tla` (`OneAskPerSend`). |
| P3 | A cancel signs nothing: cancelled, silent context, provider error and lost key give no document, no send and no retry. | `tests/presence.rs`, over every `Outcome` that is no signature. |
| P3a | A cancel or a failure keeps what was written. | `tests/presence.rs` compares the draft before and after each, and types during the confirmation, the check and the send; the model's `DraftKept`. |
| P4 | What is signed is what was reviewed, with the key it was prepared for, on the explanation the person read. | `tests/reviewed.rs`: a property test compares the digest the fake received with the SHA-256 of the reviewed envelope's signed text; the request names the prepared key and another device's signature makes no document; rewrites before, during and after the check, and a second read of the same rewrite; the model's `SignedOnWhatWasRead`. A send after reading a rewrite is confirmed: the model's `ConfirmedAfterRead`. |
| P5 | The digest is SHA-256 of the signed text, once. | `tests/reviewed.rs`. The real adapter's side is its machine qualification. |
| P6 | A document only for a signature that verifies, with the low `s`. | `tests/low_s.rs`: a valid high-s signature still gives the document, with the low `s`; other keys, other bytes and made-up bytes give none. |
| P9 | A comment stays a comment. | `tests/reviewed.rs`: a comment carries no option whatever the box picked, and the envelope passes the protocol's check. |
| P7 | A key belongs to one home node and account: its reference never resolves for another pair, and a missing key never falls back to another one. | `tests/key_scope.rs` over generated pairs, through the book's own lookup and the name a pair's key gets (`KeyScope::reference`, made from both parts with their lengths); `tests/lifetime.rs` for the key of another node. |
| P10 | Pairing binds the request, the code and "added" to one key and one pair of home node and account: the request carries the public key of the qualified key and the custody only it can ask; the code is the key's own, never the node's; the app counts itself added only when the node's device list holds that exact public key (not a label, a device id, or the node's answer to the request: the port gives only the keys the node lists, so nothing else can match); the key itself names the pair it was opened or made for (`DeviceKey::scope`), so a key is asked only at a node of that pair, and a pairing is read only at the node it was asked at. | `tests/pairing.rs` over a node in memory: a list of other keys only, the key in a second org, answers for another key or device id, a key of one pair asked at the node of another, a node that does not answer, and a property test over what the list holds. Mutants `pair-*`. |
| P12 | No software key is shipped: what the app signs with is a `Provider`, and the types that are one outside tests are a short list (`DeviceKey`, the qualification run's key, the capture build's throwaway key behind its feature); a key store's key is a `RawKey`, which no `Provider` taker accepts. | `tests/provider_impls.rs` reads every crate's source and fails on an `impl Provider for` or `impl RawKey for` that is not listed; `desktop-cng/tests/key_paths.rs` pins that the adapter's key is a `RawKey` and its overwriting path is not public. The packaged binary of a release refusing `--development-signer` is a start test of the release (`desktop/release`). Mutants `provider-impl-*`. |
| P11 | The key's lifetime: the kept key is opened first and never replaced by the app; a key is made only where none is kept; a reopened key that is not the one kept is refused; the fact that the app generated the key in the provider is recorded at creation and required at each open. | `tests/lifetime.rs` with a fake key store that records every call: open and make over every combination of what is kept and what the provider reports, and a store that has a key under the name. Deciding-line mutants in `ci/decide_mutants.py` (`life-*`, `scope-*`). On a machine, the qualification run asks the real store the same steps (`tests/store_checks.rs` runs them against a store with one fault at a time; mutants `store-*`). A name of the form of a reference is known in any case (`is_device_reference`), and the one path that replaces a key asks it first (`ref-form-*`, `overwrite-*`). |

## Verification

```sh
cargo test -p desktop-decide
CI=true python ci/decide_mutants.py
```

`ci/decide_mutants.py` (its own job of `desktop-mutants.yml` in CI) breaks each deciding line and requires the test that protects it to fail. The model and its deliberate breaks (`spec/desktop-deciding/breaks.json`) are checked with TLC as `scripts/ci/check_tla.py` checks the owner-change model.

## Messages to an agent

A message is prepared and completed the way a decision is, with the same provider, the same `qualify` and the same `finish`: `prepare_message` makes the protocol's `Message` once from the conversation the person opened (`MessageTarget`: org, team and the agent's `talkWith` as the list gave it) and the words, untouched, for the signed-in account and the id and time of the send; it is checked with `Message::validate`. The bytes the key signs are `Signed::signing_text` under the kind line of a message, so a signature of a decision is no signature of a message. `sign_request` is the one request for the provider (the key of the device it was prepared for and the SHA-256 of the text, never silent). `complete_message` makes the document only from a signature that, with its `s` made the low one, verifies with the kept key of the device the document names as its signer, and every other answer is no document. `message_body` serializes the signed message once, as the protocol's `SignedMessageInput`: those bytes are the ones kept for every post of the message, never parsed and written again, since a node takes a copy as the same message only when it is the same bytes.

| Property | Check |
| --- | --- |
| The body names what the person opened and who they are: org, team and `to` are the target's, `account` the signed-in account, and no reply hint. | `tests/message.rs`, with a target and an account that differ from the defaults, and a property test over targets and keys. |
| The text is the words written, to the byte. | `tests/message.rs`: spaces and lines kept; a property test over generated text. A text or an agent the protocol refuses is not prepared. |
| The id and the time of the body are the ones the send asked with. | `tests/message.rs`: a property test over ids and times. |
| The signing text is the protocol's text of a message, and the provider is asked for the key of the device and the digest of that text, once. | `tests/message.rs`; the binding of a completion to its body, kind and key is `agency-proto`'s proof `message_completion_binds_body_kind_and_key` (`crates/agency-proto/src/proofs/messages.rs`). |
| A document exists only for a signature of the device that was asked, over these words, under the kind line of a message. | `tests/message.rs`: another device's signature, a decision's, another words' and made-up bytes give none; every answer that is no signature gives none. |
| The posted bytes are the bytes signed. | `tests/message.rs`: a property test that the body is exactly the serialized `SignedMessageInput`, that the canonical form of the parsed message is the text that was signed, and that the signature verifies over it. |

No Kani harness runs on `complete_message` yet: the desktop's Kani harnesses (`proto-kani.yml`, group `desktop-decide`) hold the qualification, P2 and P8, and the cryptographic binding of a message is the protocol crate's proof above.

## The key's lifetime

`open_device_key` takes the record the `KeyBook` keeps for one node and account and opens the key under its reference through the `KeyStore` port. It gives a `DeviceKey` only when the key is there, its public key is the one kept, and `qualify` accepts what the provider reports of it together with the fact the record holds that the app generated it in the provider. A key that is gone, changed or refused gives none and nothing is made in its place: a new key is a new device, which the person pairs.

`make_device_key` makes a key only for a pair with none kept and under the name `KeyScope::reference` gives that pair, never over a key the provider already has. It keeps the record with the fact set, and deletes a key whose facts `qualify` refuses. The book never replaces a record (`KeyBook::with_new`); a key is taken out with `without`, which the person decides.

`DeviceKey` has no constructor outside these two functions, and both go through `qualify`: it is the one value a key can be signed with, and its custody request is a method of the `Qualified` it holds. The store's key is a `RawKey` (`sign_raw`), so a `DeviceKey` is the only `Provider` that holds one. The qualification run's own key is a `Provider` too, and the one path that makes a key over a name refuses any name of the form `agency-desktop-…` in any case, so it can never replace a device key.

`run_store_checks` is the key store's part of the qualification run: through `make_device_key` and `open_device_key` it checks on the machine that a missing name opens nothing, that a key is made and qualifies, that it opens again as the book kept it, that making a key over its name is refused and leaves it, and that deleting removes it. It uses the name of a scope no account has and leaves no key, and a key already under that name is not touched.

## Pairing

`Pairing::ask` makes the request from the key (`device_request`: the label, the public key read from the `DeviceKey` and the custody `Qualified::requested_custody` gives) and gives a waiting pairing only when the node's answer is for the same public key and the device id that key has. `Pairing::checked` reads the keys the node lists for the account (`Listing`): the pairing is added when any org lists exactly the key's public key, and waiting when none does, so a request the node took, and devices of other keys, are all waiting. A pairing of an app that one org refused (`Awaited::RefusedBy`, set by `Pairing::awaiting`) is added only when that org lists the key and every org that lists the key in use lists it too. The port carries only keys and the device id of an answer (`AskedFor`), so a field a newer node adds to a device or a request changes nothing. `Pairing::code` is `PublicKey::pairing_code` of the key. The node is the `DeviceNode` port (`POST /api/devices/requests`, `GET /api/devices`) for one signed-in account; the key keeps the pair it was opened or made for (`KeyScope`), `Pairing::ask` takes no scope of its own and asks only a node of the key's pair, and a pairing keeps that pair and is read only at a node of it. Nothing is signed: the request has no signature.
