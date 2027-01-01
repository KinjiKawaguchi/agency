# Sharing signing rules with the Android client

Status: UniFFI is the selected direction for the Android first steps (#1247),
subject to the feasibility checks below. This note changes no wire format.

## Recommendation

Use a small UniFFI boundary over `agency-proto` for Kotlin, with an incremental
path for Swift to use the same boundary. Keep private keys, presence prompts,
networking, and screens in their platform implementations. Start with the public
key operations that pairing needs; add decision signing when the app offers
decisions. Swift migration is a separate change, not a condition for the Android
inbox to ship.

This adds native build and packaging work now, but avoids another independent
implementation of security rules that already change in several languages.
Shared vectors remain necessary: a shared implementation does not check its own
language bindings, platform key adapter, or packaged libraries.

## What exists

The [protocol](protocol.md#keys-and-signatures) and
[compatibility policy](compatibility.md#signed-data) define the signed bytes.
[The vectors](../testdata/vectors.json) pin them; existing entries are append-only.

| Implementation | Existing boundary |
|---|---|
| Rust | [`canonical.rs`](../crates/agency-proto/src/canonical.rs), [`signed.rs`](../crates/agency-proto/src/signed.rs), and [`keys.rs`](../crates/agency-proto/src/keys.rs) provide canonical JSON, kind lines, signatures, key parsing, fingerprints, and pairing codes. Body types provide their validation. `Signed::sign_with` already accepts an external signer. |
| Swift | [`AgencyProtocol`](../apple/AgencyKit/Sources/AgencyProtocol) constructs signed bodies and bytes. `DeviceSigner` separates the Secure Enclave from software signers in tests. Vector tests compare bytes and verify signatures. |
| TypeScript | [`web/src/features/sign-decision`](../web/src/features/sign-decision) and [`web/src/features/conversation`](../web/src/features/conversation) construct signed bodies, [`web/src/pages/settings/model/signers`](../web/src/pages/settings/model/signers) those of device changes, and [`web/src/shared/signed-text`](../web/src/shared/signed-text) their bytes, with WebCrypto signing. Tests compare the same vectors, including P-256 verification. |

These implementations have different platform scopes. For example, Rust checks
Ed25519 signatures with `verify_strict`; Swift documents its CryptoKit verification
difference and rejects weak and noncanonical public keys before verification.
Moving Swift verification to Rust therefore needs negative-case review as well
as successful vector checks. It is not a mechanical library replacement.

The repeated work is protocol serialization and validation, not Compose or
SwiftUI. Updating several encoders for one signed-field change is a maintenance
cost of separate implementations. Put the shared boundary above `agency-proto`;
do not make that crate depend on Android, Swift, a UI, or the node's adapters.

## The alternatives

| Consideration | Kotlin implementation against shared vectors | UniFFI over Rust |
|---|---|---|
| First Android build | Ordinary Kotlin/JVM and Android dependencies; no Rust native library to package. | Add a Rust wrapper, generated Kotlin bindings, a JVM test library, and Android libraries. |
| Rules to maintain | Kotlin owns canonicalization, body validation, key parsing, signature formats, and negative verification cases in addition to the existing copies. | Reuse Rust's rules. Keep the wrapper small enough that it does not become another protocol implementation. |
| Platform signing | Android Keystore holds the key and signs the bytes. | The same: Rust receives public data, signed bytes, and signatures, never the private key. |
| Assurance | All shared vectors plus independent refusal and mutation tests. Positive vectors alone cannot prove agreement on malformed inputs. | The same boundary tests, plus library loading, generated-binding compatibility, and packaging checks. A Rust defect can affect every adopter. |
| Size and build cost | Smaller toolchain surface; any added crypto provider still needs review. | NDK and per-ABI artifacts, the Kotlin native-call runtime, and larger build caches. Measure costs before release; none have been measured for this app. |
| Swift sharing | No Swift packaging changes, but no reduction in duplicated rules. | Swift bindings can call the same wrapper after parity and platform-build checks. |
| Reversal | A Kotlin protocol module can later be replaced, at the cost of writing and reviewing it first. | The app depends on a small internal interface, so replacing the binding leaves networking and screens in place. |

Both are viable. The choice favors avoiding repeated security fixes as the native
clients grow. If native packaging or 16 KB support fails, or the library adds more
than about 5 MB to the APK, use Kotlin against the shared vectors and report the
measurement that caused the fallback. Record build time as part of that evidence.

UniFFI supports Kotlin and Swift and generates bindings, but leaves shipping the
Rust library to the application. Its documented Kotlin integration uses JNA,
which is another native dependency to package and check.
([UniFFI guide](https://mozilla.github.io/uniffi-rs/latest/),
[Gradle integration](https://mozilla.github.io/uniffi-rs/latest/kotlin/gradle.html))

## Proposed boundary

The separate [`agency-client-protocol`](../crates/agency-client-protocol/README.md)
crate depends on `agency-proto` and UniFFI. It keeps `agency-core`,
`agency-adapters`, the runtime, HTTP, and storage out of its dependency graph.
Its first exports cover public-key identity and two-phase envelope signing.

Use a few immutable records and bounded strings or byte buffers at the boundary.
Avoid exposing the entire Rust type graph. Kotlin's ordinary Client API response
models remain separate: those readers ignore unknown fields and retain safe
unknown enum cases, as [Client API compatibility](compatibility.md#node-and-apps-the-client-api-clientapi)
requires. Strict signed-body parsing is a different boundary.

| Operation | Responsibility |
|---|---|
| Read a public key | Parse through Rust `PublicKey`; return its canonical text, kind, fingerprint, pairing code, and device id. The caller compares the node's pairing answer with these local results. |
| Prepare a device-signed body | Accept a supported operation, its body, the selected signer id, and public key. Parse the matching Rust type, check its shape, and retain an immutable prepared object containing the body and exact kind-prefixed bytes. |
| Finish a prepared body | Accept the signature for that object, verify it with its retained public key and kind, and return the signed document. The caller cannot substitute a different body, kind, or key during completion. |
| Verify public data | Use Rust key parsing and verification for explicitly supported kinds. Return typed failures; a valid signature alone never means membership, freshness, or permission. |

The first operation is enough for pairing. The other operations describe the
extension for decisions and device approval; they need not all ship in the inbox
skeleton. Limit signing to `envelope`, `device`, and later `message`, with an
explicit operation for each. Do not expose account/root key creation or a generic
"sign anything" function to an app.

Preparation and completion are separate so a platform can await its presence
prompt without a Rust-to-Kotlin callback or a native thread waiting on the UI.
Use the two-phase helpers in `agency-proto`:
`Signed::<T>::signing_text` prepares the bytes, and `Signed::<T>::completed`
verifies the signature before constructing the document. The wrapper uses those
helpers without duplicating document assembly or holding open
`Signed::sign_with`'s synchronous closure across a prompt.
Keep necessary reusable validation in `agency-proto`, with tests there. In
particular, `DeviceChange` uses a flattened
operation: typed decoding alone is not proof that all unknown members were
rejected. The boundary tests must cover unknown and duplicate members explicitly.

Raw JSON entry points must impose size and nesting limits, reject ambiguous
duplicate members and unsupported signed fields, and validate integer fields
without converting through floating point. Do not advertise `canonical(Value)`
as a validator: it serializes JSON values, including numbers, while the signed
schema and its validation decide what may be signed. Never normalize Unicode,
reconstruct a signed body through a lossy response model, or omit a signed field
just because a client does not understand it.

The node remains responsible for authoritative membership, revocation, custody,
expiry, replay, and addressee checks. A projected `/api/orgs/<org>` body is not a
signed trust chain; the inbox renders what its admitted home node answers and
does not invent a signature verdict on that response.

## Platform keys and signature bytes

Android creates a P-256 key in Android Keystore, separately for each home node.
The app retains a key alias, never an exported private scalar. The future decision
signer requires the platform's presence check; canceling it produces no document
to send. Key loss or invalidation leads back to pairing, never to an unnoticed
replacement key. Swift keeps its existing Secure Enclave and `DeviceSigner`
boundary. [Android Keystore](https://developer.android.com/privacy-and-security/keystore)
supports non-exportable keys and restrictions on their use.

Report `hardware` only after checking the actual key. On API 31 and later,
`KeyInfo.getSecurityLevel()` accepts `SECURITY_LEVEL_TRUSTED_ENVIRONMENT`,
`SECURITY_LEVEL_STRONGBOX`, and `SECURITY_LEVEL_UNKNOWN_SECURE`. The last value
counts because Android guarantees at least trusted-environment security, even
when the caller cannot identify its exact kind. Refuse `SECURITY_LEVEL_SOFTWARE`,
`SECURITY_LEVEL_UNKNOWN`, and any unrecognized value. The app requires API 31;
the inbox library's lower minimum does not authorize a weaker key adapter.
([KeyInfo reference](https://developer.android.com/reference/android/security/keystore/KeyInfo#getSecurityLevel()),
[security levels](https://developer.android.com/reference/android/security/keystore/KeyProperties#SECURITY_LEVEL_UNKNOWN_SECURE))

Also inspect the created key's authentication policy. A decision signer requires
`isUserAuthenticationRequired()` and authentication for each use, with no reusable
timeout window. Verify the actual per-use setting through
`getUserAuthenticationValidityDurationSeconds()`: legacy KeyStore represents an
absent timeout as `-1`, while KeyStore2 reports `0`. Accept only those explicit
per-use representations, with authentication required and hardware-enforced;
reject positive windows and other negative values. The app requests and checks
strong biometric authentication, without an on-body extension, and requires
`KeyInfo.isInvalidatedByBiometricEnrollment()` to be true. Adding a biometric
must invalidate the key; a key invalidated this way is lost and requires explicit
re-pairing and removal of its old registration. Setting builder flags without
checking the resulting key is insufficient. A key without this policy must not
become a decision signer.
([authentication policy](https://developer.android.com/reference/android/security/keystore/KeyInfo#getUserAuthenticationValidityDurationSeconds()),
[KeyStore2 metadata](https://android.googlesource.com/platform/frameworks/base/+/android-16.0.0_r1/keystore/java/android/security/keystore2/AndroidKeyStoreSecretKeyFactorySpi.java))

Production enrollment requires confirmed hardware; software signers stay in
tests. The protocol has `hardware`, `browser` (non-extractable WebCrypto), and
`file`. A software Keystore key fits none of these names and is refused for
production enrollment. Agent messages require `hardware` by default under the
team's `talk.custody` and never accept `file`; relabeling a software Keystore key
does not make it eligible. Supporting it needs a separate policy. Custody is the
approver's signed claim, not remote attestation by this wrapper.

The adapter supplies an uncompressed SEC1 public point (`0x04`, x, y; 65 bytes),
not an X.509 SubjectPublicKeyInfo blob. Rust encodes `p256:` plus padded standard
base64 and hashes those point bytes for the fingerprint. P-256 signing is ECDSA
with SHA-256 over the complete signed text: do not prehash it and then pass that
digest to `SHA256withECDSA`. Convert the platform signature's DER form with a
checked parser to the protocol's 64 bytes, `r || s`, before completion. Swift's
raw signature takes the same completion path. The Android signer normalizes `s`
to low-s (`n - s` when `s > n/2`) before completion. A node takes only the low
`s` (agency#1420, docs/protocol.md "Keys and signatures"), and a node from before took both,
so a low-s signature works with every node.

Conversion tests cover a required leading `0x00` on a 33-byte positive DER
integer, and integers shorter than 32 bytes that need left-padding. Refuse
negative or non-minimal integers, more than 32 significant bytes, wrong tags or
lengths, and trailing bytes. Completion also rejects invalid scalar values such
as zero or values outside the P-256 order; conversion is not signature verification.

Keep access credentials and write tokens in the client transport/storage layer.
They are unrelated to a device signature and never enter the Rust interface.
Errors and logs must contain neither credentials, private keys, nor signed text.

## Pairing and inbox scope

The [Client API](protocol.md#client-api) already separates admission and pairing:

1. Admit the client to its home node and read `/api/about`, `/api/session`, and
   `/api/me`; honor the Client API range and the Android app floor when present.
2. Create the local key and post its public key, label, and verified custody to
   `/api/devices/requests`, with the session's write token. Check the returned key,
   device id, and pairing code against the locally derived values.
3. Show the pairing code and wait for approval. The first device is added from
   the node's terminal; later devices can be approved by a listed device. A change
   held for the root's presence stays waiting until it is signed. Registration is
   complete only when `/api/devices` lists this key in the relevant orgs.
4. Read each team's `TeamSnapshot`, render the node's `mine` and
   `waitingOnViewer`, and distinguish loading, empty, and failed reads. Follow
   the approved inbox mock at phone and wide widths.

This scope needs no decision envelope, federation signed read, root key, or
locally verified org history. Tests consume the real responses in
[`testdata/client/`](../testdata/client) and the kept release fixtures.

Production sign-in is a separate integration concern for either alternative:
the current app handoff requires an Apple `access.appId`, and its link association
is Apple-specific. Do not treat the existing custom-scheme route as general
Android enrollment without protocol review. A development test can use a
disposable loopback node through explicit port forwarding; accepting any LAN
caller, copying a node token, or weakening admission is not a solution.

## Build, migration, and checks

After the choice is accepted, first prove the small wrapper on Linux: generate
Kotlin bindings, load a Linux library in JVM tests, and package/load Android
libraries for the supported ABIs (initial candidates: `arm64-v8a` and `x86_64`).
Pin the Rust crate, binding generator, JNA, Gradle, Kotlin, JDK, SDK, and NDK
versions. Build the library and bindings from the same revision. Check loading
with release shrinking as well as debug builds; a Linux JVM test does not check
the APK. Compare matching release APKs with and without the facade, including
JNA and generated bindings, using identical ABI and shrinking settings. Record
both per-ABI and combined size, clean-build disk use, build time, and library load
time. The fallback threshold is about 5 MB of added APK size.

Native dependencies, including JNA, must satisfy Android's 16 KB page-size and
packaging requirements. The official guide describes both library alignment and
testing on a 16 KB environment; verify the packaged result, not just the Rust
linker options. Android build and unit-test CI uses Linux runners.
([Android page sizes](https://developer.android.com/guide/practices/page-sizes))

Swift adoption follows in small changes behind `AgencyProtocol`'s current public
interface. First run both implementations against the vectors, then replace byte
construction and public-key operations, then verification. Preserve negative
tests and review any changed rejection behavior. Generated Swift, the C header,
and Rust libraries need Apple device/simulator packaging and an Apple build
check; the Android CI does not acquire a macOS job for this migration.
([UniFFI Xcode integration](https://mozilla.github.io/uniffi-rs/latest/swift/xcode.html))

The web client stays vector-tested with WebCrypto. Sharing its implementation
would require a separate browser/Wasm decision; UniFFI adoption by native apps
does not remove that copy.

Implementation review requires these checks through the actual language binding:

- Exact canonical bytes for all canonical cases, including UTF-8 key order,
  distinct composed/decomposed strings, escaping, object null omission, and
  retained array nulls. Unsupported numbers and ambiguous objects are refused.
- Public-key text, fingerprint, pairing code, and device id; weak/noncanonical
  Ed25519 keys and malformed/compressed/off-curve P-256 keys are refused.
- Supported signed-kind vectors, including comment envelopes, custody-bearing
  device changes, and P-256 add/remove changes. Verify ECDSA signatures rather
  than expecting a newly generated signature to have identical bytes.
- Wrong kind, changed body, wrong key, malformed signature, and changed signer
  metadata or pairing answers fail at the boundary responsible for them. The
  protocol signs the body and kind, not the outer `signer` field; the node checks
  the signer against the member's devices.
- Android Keystore integration covers presence cancellation, key invalidation,
  every security-level result, authentication policy, and the DER/raw cases
  above. JVM software tests cannot establish hardware custody or exercise a real
  presence prompt.
- The exported wrapper surface contains no private-key generation or signing
  operation from `AccountKey`, and errors use fixed variants that cannot echo
  input. Prepare/finish delegates to the tested two-phase helpers in `agency-proto`.
- The inbox decodes current and earlier response fixtures, keeps unknown enum
  values safe, uses `mine` directly, and shows read failures without fake counts.

For each deciding rule, remove or invert it and name the failing test: examples
are dropping the kind line, bypassing key rejection or completion verification,
changing null handling or key order, accepting a mismatched pairing code, and
marking a software key as hardware. These are required implementation mutants,
not checks claimed for this documentation-only proposal.
