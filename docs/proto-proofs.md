# Bounded proofs of protocol acceptance gates

The Kani harnesses in `crates/agency-proto/src/proofs/` call the production
`verify_successor`, `verify_root_successor`, and `Signed::completed` functions.
The harnesses are compiled only with `cfg(kani)`; normal builds have no verifier
dependency. The message serializer and verification stubs are also compiled in
unit tests, which pin their bounded truth tables independently of the solver.
These bounded acceptance properties do not prove the whole protocol.

## Properties

| Harness | Symbolic inputs | Assertion |
| --- | --- | --- |
| `unit_authority_is_never_root` | Current version 1–256; whether the candidate names a unit and carries its sequence mark | A permitted unit change returns `Unit`, never `Root`, and `verify_root_successor` refuses it. Removing its unit and mark does not promote its signature to root authority. |
| `chain_cannot_skip_a_version_or_signature_link` | Current version 1–256; candidate version 0–65,535; correct/incorrect previous link; signature by the current or second key; candidate root key unchanged/replaced; matching/different signer and org | `Root` requires verification under the **current** root key, the current root account as signer, the same org, exactly the next version, and the current signed document's digest. A valid consecutive candidate is also accepted, so unconditional refusal does not satisfy the property. |
| `completion_requires_a_valid_signature` | All `u8` bodies; `Envelope` or `Org`; valid/invalid signature verdict | `Signed::completed` succeeds exactly when verification succeeds; a failed verification returns `NotCompleted::Signature`. |
| `message_completion_binds_body_kind_and_key` | Two bodies (0/1); signed body chosen independently; signing and verifying key independently chosen from two opaque identities; message/envelope signature kind | `Signed::completed(Kind::Message, …)` succeeds exactly for the same body, message kind and selected key. It preserves body and signer and adds no unit authority. |

The chain harness independently chooses each of its five Boolean inputs. Org and
signer ids range over `a` and `b`; the current org and root account are `a`. The
candidate root key is either the current key or a second identity, independently
of which key signed it. Other root fields, metadata, and collection sizes are
fixed. The succession family has no recovery key, pending recovery, or
delegations in its body. Unit delegation validation is abstracted as described
below. These bounds do not cover every possible org.

## Assumptions and what is not proved

Kani's stubs replace expensive dependencies, not the acceptance gates:

- The two key fixtures are opaque, distinct 65-byte values in the `PublicKey`
  P-256 representation, not encoded curve points or admissible production keys.
  Only their equality is used: decoding and curve arithmetic belong to the
  abstraction boundary. The proof module is a child of `keys` so these fixtures
  need no public constructor or visibility change.
- `PublicKey::verify` is a key-aware abstract verification verdict: `r` verifies
  only under the current key and `u` only under the second key. Other tokens
  fail. The production gate must supply the correct key; checking the candidate's
  proposed key instead fails the property. The abstraction assumes distinct keys
  cannot verify each other's signatures. It does **not** prove Ed25519/P-256,
  wrong-key rejection in those libraries, signature encodings, or unforgeability.
- The `completion_requires_a_valid_signature` harness pins verification refusal,
  not the full promise that a different body, kind, or key is refused.
- `Signed::digest` identifies the fixture document by its signature token.
  Distinct `p` and `q` represent matching and nonmatching links. SHA-256 collision
  resistance and the real digest's serialization are assumptions.
- `std::fmt::format` returns an empty error string. Refusal wording is outside
  the acceptance properties; the production error branches still run.
- The succession and `completion_requires_a_valid_signature` harnesses replace
  `canonical_of` with one fixed JSON text. The message harness instead serializes
  the two bounded u8 bodies as their distinct canonical encodings, `0` and `1`.
  Its signature token encodes an independent body, kind and opaque key; the
  verification stub compares all three to the actual supplied bytes and key.
  All 32 combinations are explored, including successful completion. Canonical
  encoding of real Message objects, JSON/FFI parsing and actual signature
  arithmetic still rely on the vectors and generated-input tests.
- `OrgDefinition::validate` and `check_shape_change` succeed. The proofs exercise
  succession gates even when these independent validators allow the candidate;
  they do not establish well-formedness or shape migration rules.
- In the unit harness, `check_unmarked` and `is_marked` allow the unit candidate.
  The production unit succession function still determines `Succession::Unit`.
  Delegation permissions, the sequencer signature, subtree confinement, and
  changes to root fields are not proved here.

Recovery, genesis, version exhaustion at `u64::MAX`, parsing unbounded data,
replay state, storage, the node's clocks, and concurrent updates are outside this
slice. Existing Rust tests and protocol vectors remain necessary.

## Run

Use Kani 0.68.0 on Linux. Its setup installs the matching Rust nightly and CBMC:

```sh
cargo install --locked kani-verifier --version 0.68.0
cargo kani setup
cargo kani -p agency-proto --lib -Z stubbing --harness proofs:: --output-format terse
```

Every harness has an explicit loop-unwinding bound of 66, enough for the
65-byte key equality loop and its terminating check. Unwinding assertions,
overflow checks, and memory checks remain enabled: hitting the bound is a failed
verification, not a proof.

The `proto-kani` CI check is initially advisory: it is not a required ruleset
check and `.github/advisory-checks` lists that exact name as advisory. A proof failure
still appears as a failed job. It must not become a train requirement until its
runtime and reproducibility have been reviewed.

## Mutation checks

Run each mutation separately, then restore it. A compiler error, timeout, or
unwinding failure is not a killed mutant; the corresponding harness must fail
its property assertion.

| Production mutation | Harness that must fail |
| --- | --- |
| Remove the consecutive-version comparison | `chain_cannot_skip_a_version_or_signature_link` |
| Remove the previous-digest comparison | `chain_cannot_skip_a_version_or_signature_link` |
| Check the candidate's root key instead of the current root key | `chain_cannot_skip_a_version_or_signature_link` |
| Remove the signer/account comparison | `chain_cannot_skip_a_version_or_signature_link` |
| Remove the org comparison | `chain_cannot_skip_a_version_or_signature_link` |
| Bypass `next.verify` in root succession | `chain_cannot_skip_a_version_or_signature_link` |
| Return `Root` from unit succession | `unit_authority_is_never_root` |
| Let `verify_root_successor` accept other succession kinds | `unit_authority_is_never_root` |
| Bypass the verification refusal in `Signed::completed` | `completion_requires_a_valid_signature` |

The message harness also catches these production mutations (each separately):

| Production mutation | Harness that must fail |
| --- | --- |
| Bypass the verification refusal in `Signed::completed` | `message_completion_binds_body_kind_and_key` |
| Give `Kind::Message` the envelope kind line | `message_completion_binds_body_kind_and_key` |
| Replace the supplied body with fixed canonical text in `Signed::signing_text` | `message_completion_binds_body_kind_and_key` |
