# Authenticated message signing

`MessageSigning.tla` models one `MessageSigner.sign` operation. `Start` freezes
`MessageToSign.submission`, including its recipient; `Edit` changes an independent
editor value. `ChangeLabel` changes a separate display label, which must never
substitute for the signed recipient in the prompt.
`Callback` and `Cancel` map to `BiometricAuthentication.PromptResult` and coroutine
cancellation. `Complete` maps to `SigningOperation.complete` after authentication,
including operation identity, context and key checks. `Handoff` maps to its final
context/key/cancellation checks before returning the verified document.

Bounds: two opaque editor/recipient values and two independent display labels;
one original and one changed connection/key;
one original and one substituted CryptoObject. Context generations do not revert:
reconnecting the same account must create a new session. All possible step orders
within these bounds are explored, with no eventual-completion assumption.

The invariants and their deliberate breaks pin:

- `PromptNamesSignedRecipient`: the prompt names the frozen signed recipient,
  even when the independent display label differs.
- `FrozenBody`: completion uses the selected text, never subsequent editor text.
- `SameOperation`: only the exact authorized signature operation can complete.
- `CheckedCompletion`: connection, key and cancellation checks hold at signing.
- `CheckedHandoff`: they hold again when the verified document is returned.
- `AtMostOneCallback`: late/duplicate callbacks cannot settle the prompt again.

The checks and their following synchronous step are atomic in the model. The
host must use one dispatcher for session changes and signing, and its key check
must validate the actual key. Coroutine cancellation is cooperative; no claim is
made that a concurrent cancellation can undo already completed synchronous code.
The model records validity at handoff, not forever after it: durable retention and
submission must check the host's current session again. Key/provider changes
within a cryptographic call, Android hardware behavior, key generation, storage,
network delivery, and eventually sending a message are not proved here.

The Rust Kani harness `message_completion_binds_body_kind_and_key` covers
shared `Signed::completed` with two opaque keys and two bounded body values;
cryptography is abstracted. Real message JSON and signatures are covered by the
native vectors, plus JVM criteria through Rust. Kotlin mutations remove the
corresponding checks; Robolectric captures the actual prompt and exercises
cancellation, wrong authentication type, duplicate callbacks, and platform errors.
An English/Japanese prompt criterion compares the captured title with the actual
completed document while supplying a misleading display label. It also checks
the full text. Org/team presentation and physical prompt layout are not proved
by this bounded model.

```sh
python3 -I scripts/ci/check_tla.py --spec-dir spec/android-signing --module MessageSigning
```
