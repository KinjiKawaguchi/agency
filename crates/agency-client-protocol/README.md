# Native client protocol boundary

This UniFFI crate exposes a small part of `agency-proto` to Kotlin and Swift.
It has its own Cargo workspace so binding generation and native packaging do
not become dependencies of the node. The
[Android probe](../../android/protocol-probe/README.md) builds this same library,
generates Kotlin bindings, and measures its release APK on Linux.

## Public API

- `public_key_details(public_key)` reads the canonical Ed25519 or uncompressed
  P-256 encoding through `agency-proto`. It returns the key's text, fingerprint,
  pairing code, device id, and whether it is Ed25519.
- `prepare_envelope(body_json, signer, public_key)` reads the closed `Envelope`
  schema and runs its shape validation. It returns an immutable
  `PreparedEnvelope` holding that body, signer, key and exact signing bytes.
- `prepare_message(body_json, signer, public_key)` reads the closed `Message`
  schema and validates its target, text, optional reply id and timestamp. Its
  immutable `PreparedMessage` offers the same two methods, with `Kind::Message`
  signing bytes. A decision signature cannot complete a message.
- `prepare_device_removal(org, account, device, at, signer, public_key)` makes the
  change that removes `device` from `account`'s devices in `org`, from typed fields,
  never from JSON. The body has no unknown or duplicate member, and a device cannot be
  added or renamed through it. Each id is read by `Id::parse` and `at` by
  `Timestamp::parse`; a failure is `InvalidDeviceChange` (`InvalidSigner` for the
  signer). `signer` is the device that signs, as the org lists it: it is not required
  to equal the key's device id, since the node verifies against the key it lists for
  that id. The immutable `PreparedDeviceChange` offers the same two methods, with
  `Kind::Device` signing bytes, and `completed` returns the canonical JSON of the
  signed change, the body of `POST /api/devices/changes`. A P-256 signature must have
  a low `s`: a high-`s` one never completes.
- `read_held_terms(terms_json)` reads the answer of `GET /api/orgs/<org>/root-changes/<id>/approval`
  strictly (a field or a kind it does not know, a change of another org than the terms', or more than
  64 KiB is `InvalidHeldApproval`) and returns the fields an approval binds, as typed values. A client
  draws its confirmation from this result and from nothing else.
- `prepare_held_approval(terms_json, device, public_key, at, ends, once)` makes the approval of that
  change: the digest of the change's fields is computed here from the parse `read_held_terms` gives,
  never taken from anyone, and the body takes the org, root, account and newest version from the terms.
  `ends` is after `at` and at most ten minutes later, and `once` is 32 lowercase hex characters. The
  immutable `PreparedHeldApproval` is read by three functions that take it: `held_approval_signing_text`
  (kind line `agency/v1/held-approval`), `held_approval_change_digest` and `complete_held_approval(prepared,
  signature)`, which returns the canonical JSON that
  `POST /api/orgs/<org>/root-changes/<id>/approve` takes. Which kinds a client offers, the custody of the
  device and every check of listing, time and use remain the client's and the node's.
- `PreparedEnvelope.signing_text()` returns a copy of the kind-prefixed UTF-8
  bytes from `Signed::signing_text`. The platform signs those bytes after its
  presence prompt. It must not re-encode the text or hash it twice.
- `PreparedEnvelope.completed(signature)` calls `Signed::completed` with the
  retained values, verifies the signature, and returns the signed document as
  canonical JSON. Completion accepts no replacement body, signer, kind or key.
  A cancelled prompt produces no document. Close the generated Kotlin object
  after completion or cancellation; it implements `AutoCloseable`.

The signature is standard padded base64 of 64 bytes: Ed25519, or P-256 ECDSA
with SHA-256 as `r || s`. Android Keystore and Secure Enclave DER signatures must
be converted by the platform adapter before completion. No private key enters
this API. It exposes no key generation, arbitrary canonicalization, account or
root signing, or device changes other than a removal. Other kinds need their own
reviewed entry points, including strict validation of flattened device changes.

## Validation and limits

Public-key input is at most 128 UTF-8 bytes; envelope and message JSON are each
at most 65,536. Message fields are strings, with an optional reply id; unknown
and duplicate members, including duplicate null reply ids, are refused.
The envelope and payload reject unknown and duplicate members, including
escaped spellings of duplicate names. Their closed schema permits only one
nested payload object: no arrays, arbitrary nested values or numeric fields.
Malformed identifiers, targets, choices, times and overlong answers fail the
protocol's own shape checks. The byte limit also accepts a maximum-length
answer whose Unicode characters are all written as JSON escapes.
A removal's ids are at most 40 characters of lowercase letters, digits and `-`, and its
time is an RFC 3339 UTC time; nothing else is read.

Errors are fixed typed variants and contain none of the input. Valid signatures
do not establish membership, revocation status, key custody, freshness, replay
status or permission; the node checks those. A signer is a selected device id
from the org, which can include an existing id such as `laptop`, so it is not
required to equal the key's suggested pairing id. The native app must keep
production keys in the hardware-backed store described in the
[signing design](../../docs/android-signing.md).

## Checks

Use the development environment's build wrapper for:

```sh
cargo test --manifest-path crates/agency-client-protocol/Cargo.toml --locked --workspace --all-features
cargo clippy --manifest-path crates/agency-client-protocol/Cargo.toml --locked --workspace --all-targets --all-features -- -D warnings
```

Set `CARGO_TARGET_DIR` to disposable build storage. Tests use public keys,
bodies and signatures from `testdata/vectors.json`; they need no private scalar.
They cover Ed25519 and P-256 completion, Unicode signing bytes, malformed and
noncanonical keys, changed bodies and wrong keys or kinds, malformed signatures,
and ambiguous signed JSON. Generated Unicode cases check that accepted message
text is preserved exactly and that equivalent JSON keeps the same signing bytes.
The [bounded completion proof](../../docs/proto-proofs.md) checks body, kind and
key binding under an abstract signature model; it does not prove this JSON/FFI
adapter or the cryptographic primitives. Linux JNA and the hosted 16 KB Android probe exercise
the generated bindings against the same public vectors. Any added export is
measured again before the resulting APK is accepted.
