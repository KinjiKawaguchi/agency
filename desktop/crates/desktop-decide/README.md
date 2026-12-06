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

The key provider is the `Provider` port. The Windows adapter answers it with the platform's presence check; the tests answer it with a recording fake that signs with a software key held only by the tests.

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

## Verification

```sh
cargo test -p desktop-decide
CI=true python ci/decide_mutants.py
```

`ci/decide_mutants.py` (its own job of `desktop-mutants.yml` in CI) breaks each deciding line and requires the test that protects it to fail. The model and its deliberate breaks (`spec/desktop-deciding/breaks.json`) are checked with TLC as `scripts/ci/check_tla.py` checks the owner-change model.
