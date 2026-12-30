# Bounded proofs of protocol acceptance gates

The Kani harnesses in `crates/agency-proto/src/proofs/` call the production
`verify_successor`, `verify_root_successor`, `unit_keys::check_unmarked` (through
`verify_successor`), `Signed::completed`, and the envelope's age checks
(`envelope::is_within_its_life`, `envelope::is_past_its_life`), and the check of an owner device's approval of a
draft (`root_approval::check_root_approval`, `root_approval::approving_device`) and of a held change
(`held_approval::check_held_approval`, `held_approval::approving_held_device`), and the decision on a reader's verdict line (`verdict::Verdict::accepts`), and the check of the node's proof on a call that changes a team's work (`runtime_proof::is_taken`, which `runtime_proof::is_proved_by` runs on a proof taken apart), and the check that a claim link's redeem was signed by the device key it names (`claim::proves_key`). They are compiled
only with `cfg(kani)`; normal builds have no verifier dependency. The message
serializer and verification stubs are also compiled in unit tests, which pin their
bounded truth tables independently of the solver. They are bounded proofs of the
checks #1740 names, not a proof of the whole protocol:

| Check | Harness |
| --- | --- |
| A version signed by a unit's key changes no field of the root | `a_units_key_changes_no_field_of_the_root`, and `unit_authority_is_never_root` for the authority it gets |
| A version that does not follow the current one is refused | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| A version of an agent's key that places a team on a node outside the org is arming (agency#3525) | `a_node_is_in_the_org_exactly_when_its_origin_is_the_origin_of_a_team_of_prev` |
| A signature by another key than the one the check needs is refused | the two chain harnesses (the current root key, never the candidate's), `message_completion_binds_body_kind_and_key` and `completion_requires_a_valid_signature` |
| The node a member sends to after a recovery is taken only from a finish the recovery key signed, and is the one its start named | the seven `the_root_node_…` harnesses (`root_node_after`) |
| An envelope past its expiry is refused | `an_envelope_is_taken_exactly_within_its_life` and `an_envelope_is_expired_exactly_after_its_life` |
| An owner device's approval of a draft is taken only for this org, root, newest version, draft and words, signed for the approval kind by a listed, unrevoked device of the root's account that it names (agency#4220) | `an_approval_is_taken_only_for_this_org_root_version_and_draft` and `an_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names` |
| An owner device's approval of a held change is taken only for this org, root, newest version, handle and change, signed for the held-approval kind (never the draft-approval kind) by a listed, unrevoked device of the root's account that it names; and the node's table never lets a device approve a version an agent's unit key signed, nor less than the hardware put a key in the org or let browsers write (agency#2794) | `a_held_approval_is_taken_only_for_this_org_root_version_and_change` and `a_held_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names`; the table, a finite map over the held kinds, by the unit test `every_kind_is_in_the_table_and_none_arms_below_the_hardware` over every kind |
| A reader's verdict line is taken only for the head of the verdict, from an Ed25519 key, with that key's signature over the verdict (agency#4354) | `a_verdict_line_is_taken_only_for_its_head_from_an_ed25519_key_that_signed_it` |
| A call that changes a team's work is taken as the node's only with a proof of exactly `at`, `id` and `sig`, a time and an id of their shapes, and the node key's signature of the mark, `at`, `id` and the hash of the call without its proof (agency#5114) | `a_proof_is_taken_only_with_three_members_of_their_shapes_that_the_key_signed_for_this_call` |
| The definition names as a node's proof keys one or two keys, none twice and none that stands for something else in it (agency#5153) | `a_proofs_keys_are_taken_exactly_when_they_are_one_or_two_distinct_and_unreserved` |
| A claim link's redeem takes the device key it names only with that key's signature over the link's code, under its own kind line | `a_redeem_proves_its_key_only_with_that_keys_signature_over_its_code` |

The display of permissions has a separate exhaustive unit test,
`only_a_pass_is_shown_as_can_and_neither_result_offers_approval`. It runs
`PermissionLevel::of` over both possible booleans for seeing and working.
For unit changes, `every_hold_capacity_and_mark_result_has_one_display_decision`
checks all eight combinations of the hold decision, evidence of room for
a hold and permission to mark. A hold uses only the waiting list result,
an uncertain place gives no answer and a mark uses only the mark result.
These tests cover translation. The integration tests compare displayed
scopes with actual signed handlers, including generated removal counts,
allowances and versions that also arm.

## Properties

| Harness | Symbolic inputs | Assertion |
| --- | --- | --- |
| `unit_authority_is_never_root` | Current version 1–256; whether the candidate names a unit and carries its sequence mark | A permitted unit change returns `Unit`, never `Root`, and `verify_root_successor` refuses it. Removing its unit and mark does not promote its signature to root authority. |
| `agent_unit_authority_is_never_root` | Current version 1–256, with an agent-held delegation; whether the candidate names a unit and carries its sequence mark | A permitted version of an agent's key returns `AgentUnit`, never `Root` or `Unit`, and `verify_root_successor` refuses it. |
| `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` | Current version 1–256, with an agent-held delegation; whether the check's answer for the version is arming (a person, a device or a delegation added) | `agent_unit_keys::check_unmarked` and `verify_successor` refuse the version exactly when the answer is arming, and take it otherwise (with a mark): the gate follows the answer both ways, so a gate that refuses everything fails it. |
| `a_node_is_in_the_org_exactly_when_its_origin_is_the_origin_of_a_team_of_prev` | The org's nodes are the origins `a` and `b`; the node of a team is `a`, `b`, `c` (an origin no team of `prev` has) or `x` (no origin) | `agent_unit_keys::is_outside_the_org`, the decision `check_agent_change` makes for each team it places (a version of an agent's key that puts a team on a node outside the org is arming, agency#3525), is true exactly for `c` and `x`: a node is the org's only when its origin is the origin of a team of `prev`, and a node with no origin never is. All four are reached (`kani::cover!`). |
| `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` | Current version 1–256; candidate version 0–65,535; correct/incorrect previous link; signature by the current or second key; candidate root key unchanged/replaced; matching/different org; the signer is the current root account | `Root` requires verification under the **current** root key, the current root account as signer, the same org, exactly the next version, and the current signed document's digest. A valid consecutive candidate is also accepted, so unconditional refusal does not satisfy the property. |
| `chain_cannot_skip_a_version_or_signature_link_signed_by_another` | The same, with the signer not the current root account | `Root` requires verification under the **current** root key, the current root account as signer, the same org, exactly the next version, and the current signed document's digest. A valid consecutive candidate is also accepted, so unconditional refusal does not satisfy the property. |
| `message_completion_binds_body_kind_and_key` | Two bodies (0/1); signed body chosen independently; signing and verifying key independently chosen from two opaque identities; message/envelope signature kind | `Signed::completed(Kind::Message, …)` succeeds exactly for the same body, message kind and selected key. It preserves body and signer and adds no unit authority. |
| `completion_requires_a_valid_signature` | All `u8` bodies; `Envelope` or `Org`; valid/invalid signature verdict | `Signed::completed` succeeds exactly when verification succeeds; a failed verification returns `NotCompleted::Signature`. |
| `a_redeem_proves_its_key_only_with_that_keys_signature_over_its_code` | Two codes (`a`/`b`), the one signed and the one sent chosen independently; signing and named key independently chosen from two opaque identities; the redeem or the message kind line | `claim::proves_key` is true exactly for the named key's signature of the redeem kind over the code sent. Both answers are reached (`kani::cover!`). |
| `a_units_key_changes_no_field_of_the_root` | Current version 1–256, with unit `a` delegated to account `a` under the second key and the sequencer key set; a candidate signed by the unit's key and marked, in which each of six fields of the root is independently kept or changed: the account, the root key, the recovery key, a pending recovery, the sequencer key, the delegations | A candidate that changes any of them is refused; one that changes none is taken only as `Unit`, never `Root`. Both a taken and a refused unchanged candidate are reached (`kani::cover!`). |
| `the_root_node_…` (seven harnesses: `the_root_node_is_taken_from_a_finish_the_recovery_key_signed_and_the_start_named_it_in` and six that refuse) | The current version (fixed: its number is the chain harnesses' input) has a recovery key and a start that waits, naming the node `n` or none. The candidate is signed by the recovery key, the root key or neither; follows the current version or not; has the change of a finish or another (the sequencer key set); and carries a pending of its own naming another node `m`, or none | `root_node_after` returns a node exactly when the start named one and the candidate is signed by the recovery key, follows the version, has the change of a finish and carries no pending; that node is the start's (`n`), never the candidate's (`m`); and a node returned means `verify_successor` took the candidate as `RecoveryFinish`. A version the root key signed, one no current key signed (in a run of its own for a finish-shaped one, which is the one that reaches the rule after the signature check), and a version that is not a finish return none. |
| `an_envelope_is_taken_exactly_within_its_life` | Every age, to the nanosecond: whole seconds over all of `i64`, and a fraction of a second of the same sign | `is_within_its_life` holds exactly when the age, truncated to whole seconds, is from 5 minutes ahead to 7 days old; at a whole second or more past 7 days it is refused. |
| `an_envelope_is_expired_exactly_after_its_life` | The same ages | `is_past_its_life` holds exactly when the age in whole seconds is more than 7 days, and an expired age is never within its life. |
| `an_approval_is_taken_only_for_this_org_root_version_and_draft` | The newest version of org `a`, root key one, root account `a`, which lists the device `a` (key two), signed `p`; an approval by that device, named as its signer and signed for the approval kind, whose org, root key, account, `after`, `afterDigest`, `draft` and `words` are each the newest version's and the draft's or not, and in time or not as the verifier picks | `check_root_approval` takes it only when all seven are the newest version's and the draft's, and then answers the device `a`. An approval taken and one refused only for its time are both reached (`kani::cover!`). |
| `an_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names` | The same version, which revokes key two or nothing; an approval of this draft that names the device `a` or `b` (a device the version does not list under the root's account), names it as its signer or names `c`, and is signed by key two, a third key or the root key, for the approval kind or the envelope's | `approving_device`, which `check_root_approval` calls once the bound fields agree, answers a device exactly when the approval names `a` as its signer, key two is not revoked, and key two signed it for the approval kind; that device is `a`. |
| `a_held_approval_is_taken_only_for_this_org_root_version_and_change` | The same newest version; the held change `h` of org `a`, whose fields digest to `c`; an approval by the device `a`, named as its signer and signed for the held-approval kind, whose org, root key, account, `after`, `afterDigest`, `handle` and `change` are each the newest version's and the change's or not, and in time or not as the verifier picks | `check_held_approval` takes it only when all seven are the newest version's and the change's, and then answers the device `a`. An approval taken and one refused only for its time are both reached (`kani::cover!`). |
| `a_held_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names` | The same version, which revokes key two or nothing; an approval of the change that names the device `a` or `b` (a device the version does not list under the root's account), names it as its signer or names `c`, and is signed by key two, a third key or the root key, for the held-approval kind, the draft-approval kind or the envelope's | `approving_held_device` answers a device exactly when the approval names `a` as its signer, key two is not revoked, and key two signed it for the held-approval kind: a signature for an approval of a draft is no approval of a held change. |
| `a_verdict_line_is_taken_only_for_its_head_from_an_ed25519_key_that_signed_it` | Whether the line names the verdict's head (`h`) or another (`o`); whether the key is the first fixture (an Ed25519 key) or the second (a key of another kind); whether the signature is the first key's or the second's | `Verdict::accepts` is `Ok` exactly when the line names the head, the key is Ed25519 and the signature is that key's; a key of another kind with its own valid signature, and the first key with the second's, are refused. |
| `a_proof_is_taken_only_with_three_members_of_their_shapes_that_the_key_signed_for_this_call` | The number of members of the proof (any `usize`); whether `at` and `id` are of their shapes; whether the call has a hash and whether it is the hash the signature covers; whether the signature is the first key's token `s` or another `u`; whether the key checked against is the first fixture or the second | `runtime_proof::is_taken` takes a proof exactly when all hold: three members, a time and an id of their shapes, a call that has a hash, and the first key's signature of exactly the text `agency-runtime-op/v1`, `at`, `id` and that hash, one on each line. A proof of another number of members, a call with no hash, another hash, another key, or a signature that is not the key's is never taken. |
| `a_proofs_keys_are_taken_exactly_when_they_are_one_or_two_distinct_and_unreserved` | Up to three keys and up to two reserved ones, each a symbolic number that may equal any other | `org_nodes::proof::keys_fault` finds nothing exactly when there are one or two keys, they differ and none is reserved. **Assumed:** a key is read only by equality; which keys of a definition are reserved (`reserved_keys`) is not proved and is held by the tests of `tests/org_node_proof.rs`, one for each role |

The two chain harnesses are one proof divided by one input, whether the signer is the
current root account. They share a body (`check_chain` in `proofs/succession.rs`) that takes
that input, and every other input is as free in each as in the whole, so together they
cover every combination of the five Boolean inputs, each independently chosen. The
division keeps the longest proof short: in one measurement (Kani 0.68.0) the solver took
25 s and 16 s for the two, and 41 s for one harness over all the inputs; pinning another
input divides it less evenly (the signing key 32 s and 36 s, the link 25 s and 37 s, the
org 16 s and 28 s, the candidate's root key 39 s and 41 s).

Org and
signer ids range over `a` and `b`; the current org and root account are `a`. The
candidate root key is either the current key or a second identity, independently
of which key signed it. Other root fields, metadata, and collection sizes are
fixed. The succession family has no recovery key, pending recovery, or
delegations in its body. Unit delegation validation is abstracted as described
below. These bounds do not cover every possible org.

### The desktop's decisions

`desktop/crates/desktop-decide/src/qualify.rs` holds two harnesses of its own, run as the group `desktop-decide` (through the desktop workspace, `--manifest-path desktop/Cargo.toml`):

| Property | Harness |
| --- | --- |
| P2: a key is accepted for signing exactly when its policy says hardware, generated there, not exportable, not archivable, and asks for presence at each use, for every policy | `qualify::proofs::a_key_is_accepted_only_when_hardware_generated_there_not_copyable_and_asking_presence` |
| P8: the custody an approval carries is never above the one the request asked for (none asked is `file`), for every request | `qualify::proofs::an_approval_never_raises_the_custody_a_request_asked_for` |

Both are over every value of their inputs (`kani::any`), with no loop and no stub: what is assumed is only the code of `qualify` and `approved_custody` as compiled.

## Assumptions and what is not proved

- **The placing of teams (agency#3525).** The harness proves the decision for one node against a list of origins, with `home_node_origin` replaced by a function that reads a letter as an origin: how an origin is normalized (the host in lower case, the default port left out, nothing looser) is `home_node_origin`'s own, and its tests and the property test `which_versions_arm_is_decided_by_prev_s_team_origins_alone` (`tests/agent_unit_team_origins.rs`) cover it. Which teams are looked at (the ones new or moved, never one left on its node, and the org's nodes taken from `prev` alone) is not in the proof: the same property test draws the origins of `prev` and of the version, spellings and near misses among them, and compares the verdict with the rule, and each line of it is checked by a mutant. The walk over the teams runs on lists, which the verifier does not finish with strings and ids.
- **The proof a moved team is asked for (agency#5153).** A version of an agent's key that would change or drop the node's proof a team is asked for is arming. That an arming version is not taken is the harness `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm`; that such a change is arming has no harness, since the walk over the teams compares definitions, and is checked by `an_agents_version_is_taken_at_once_exactly_when_the_teams_proof_is_kept` (`tests/org_node_proof_moves.rs`) over its whole domain: two nodes, each asking for nothing, for one of two keys or for the other mode, and one team kept, written differently, moved or taken away. Assumed: each team is looked at alone, so more teams or nodes add no case. A person's unit key keeps every team where it was, and the member whose account key a proof names is kept by a rule of its own (`an_agents_key_does_not_remove_the_member_whose_key_a_proof_names`).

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
- The completion harness pins the verification refusal, not the full promise
  that a different body, kind, or key from the one that signed is refused.
- `Signed::digest` identifies the fixture document by its signature token.
  Distinct `p` and `q` represent matching and nonmatching links. SHA-256 collision
  resistance and the real digest's serialization are assumptions.
- The verdict harness takes the line already taken apart: `parse_line`'s whole-form rule, the signed text's canonical JSON and the real Ed25519 check are outside it, pinned by the unit tests of `verdict`, by `testdata/verdict.vectors.json` (checked by the protocol's code, by the command and by a second implementation) and by mutants of the deciding lines. `PublicKey::is_ed25519` is replaced by "is the first fixture", so the second fixture stands for a P-256 key, whose signature the production gate must still refuse.
- The proof harness (`runtime_proof`) replaces `is_proof_time` and `is_proof_id` by "is the word `t`" and "is the word `i`", and `PublicKey::verify` by "the token `s` under the first fixture, for exactly the bytes `agency-runtime-op/v1\nt\ni\nh`" (and for the seven texts that differ from it in the time or the id, `x` for `t` or `i`, or in having no hash: the stub reads the message once by position, as the mark, a line break, `t` or `x`, a line break, `i` or `x`, a line break and `h` or nothing, which is exactly those eight texts). The harness takes the proof already taken apart and the hash already made: that the proof is a JSON object with those three members as text, and what a real time and id are, are pinned by the unit tests of `is_proved_by`, `is_proof_time` and `is_proof_id`, and the real hash of the canonical JSON of the body without its `proof` by the shared example of the harness (`the_shared_example_of_the_harness_is_reproduced_byte_for_byte`) and by the tests that change each member; SHA-256, canonical JSON and the signature schemes are assumptions. The harness does not prove that the runtime's own check of the window of time and of ids seen once is right: that is the runtime's. It does not prove that the key is kept apart from other processes of the account: `docs/protocol.md` says it is not. `is_taken` and `is_proved_by` have no caller in the node: the node only makes proofs and the harness checks them, so the harness is a model of that check and is not run on a call of the node's. The lines of `prove` (the ones that name the call, its time and its id) are held by the tests that change each member of a proved call, the shared example of the harness and the hand mutants of `runtime_proof`, not by a harness.
- The redeem harness replaces `PublicKey::verify` by a token that names one key, one kind line and one code. That the node calls `proves_key` before it takes the key is not in the harness: it is `a_key_the_browser_does_not_show_it_holds_is_refused_and_the_link_is_not_spent` (`crates/agency-node/tests/claim_redeem.rs`). The curve arithmetic of the two signature schemes is an assumption, pinned by the test vector `claimRedeem`.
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
- In the agent-key harnesses, `agent_unit_keys::check_unmarked` (the first one) or
  `agent_unit_keys::verdict` (the second) is replaced: the first allows any version, the second
  answers arming or not, as the version's note says. What the harnesses prove is the gate around
  the difference: a version of an agent's key is `Succession::AgentUnit`, never `Root`, and it
  is taken exactly when the answer is not arming. **The classification itself** (which change
  is marked, which arms and which is refused) **is not proved by Kani: it is pinned by
  `tests/agent_unit_keys.rs` and the tests beside it, and by mutants of its deciding lines run
  by hand.** **What the difference leaves as it was** (the root, the owner, members' accounts,
  roles and keys, the nodes of teams, budgets and targets outside the reach) is not proved by Kani, whose
  bounds cannot hold a definition with strings and sets: `tests/agent_unit_keys.rs` checks it as
  a property over a catalogue of edits, alone and in pairs, run on every `cargo test`.
- In the agent-key harnesses, `unit_keys::check_unmarked` (the rule of a person's key) is replaced by a function that
  answers with a unit or a refusal, whichever the verifier picks (`kani::any()`). Every version the harnesses build
  names a unit whose delegation, in the current version, is an agent's, so the dispatch in `unit_keys::succession`
  takes the agent's rule and never calls it. The rule reads the unit's subtree through hash sets, which the verifier
  cannot bound. The answer is over-approximated, not dropped: a break of the dispatch that sends such a version to the
  person's rule (turned off, or reading the delegation from the candidate instead of the current version) is checked
  against the properties and fails them. **Assumed:** the documents carry no person's delegation (a unit that holds
  both is refused by `agent_unit_keys::validate`, which the harnesses do not claim). `kani::cover!` lines show that
  each harness reaches an agent's version taken and, in the second, one refused.

- In `a_units_key_changes_no_field_of_the_root`, `unit_keys::check_unmarked` runs as it is up to its
  check of what changed below the unit (`check_subtree_change`), which is replaced by a function that takes or
  refuses, whichever the verifier picks: it reads the unit's subtree through hash sets, whose keys the verifier takes
  as any value, and a run of the real one on a single fixed version did not finish in ten minutes. **What is proved
  is the line of `check_unmarked` that compares the root** (`next.body.root != now.root`), which refuses before that
  check. `residual`, inside it, keeps the root too, so the two refuse the same versions; the residual's own rule
  (what may change below the unit, the targets, budgets, heads and quotas) is not proved by Kani and is held by
  `tests/unit_keys.rs`. `is_marked` answers yes, as in the unit harness. The org has no units, and the agents'
  delegations are not among the changed fields: comparing their lists of ids took the run past fifteen minutes;
  `a_units_key_changes_nothing_of_the_root` in `tests/unit_keys.rs` changes them, with the six others, through the
  same line. An agent's key (`agent_unit_keys`) has its own rule, which these harnesses do not reach.
- The expiry harnesses take the age as given: the subtraction of the signed time from the node's (`now - at`, in
  the `time` crate) and the parsing of the signed time (`clock::parse`) are assumed. A harness over two times, through
  the crate's calendar arithmetic, did not finish in ten minutes. Each place that takes an envelope calls
  `Envelope::is_fresh`, which is `is_within_its_life(now - at)` once the time parses; a time that does not parse is
  never fresh. A member's message (an hour, `message::is_fresh_at`) and an agent's message use their own function and
  are not proved here.
  The calls are held by tests that fail when the call is removed: the team's node
  (`accept_envelope_for` in `agency-core`) by `crates/agency-node/tests/envelope_life.rs`, and the home node that
  relays a decision (`signed_decisions`) by `refusal_codes.rs`.

- The approval harnesses read every time as one instant (`clock::parse`) and replace `root_approval::check_time`
  with a function that takes or refuses as the verifier picks: the arithmetic of the 60-second skew and the 10-minute
  life is pinned by the unit tests of `root_approval` (`an_approval_lives_at_most_ten_minutes_and_ends_on_the_nodes_clock`),
  each line checked by a mutant. `is_once` answers that the one-time id is well formed; its form is pinned by
  `the_digests_are_of_the_canonical_text` and a mutant. What the harnesses prove is that no approval is taken, whatever
  the time and the id say, when a bound field, the device or the signature is wrong.
- `OrgDefinition::device` (the lookup of a member's device, which envelopes use too) is replaced by one that reads the
  fixture's members by place: the device `a` of the account `a`, or `b` of `b` where the version has that member, and
  none for any other pair; and `root_approval::is_revoked` by one that compares the key with the first key of
  `revoked` by its first byte (the fixture revokes at most one key, and its keys, `[n; 65]`, differ in every byte).
  Their searches, unwound to the bound of 66 that comparing 65-byte keys needs, with such a comparison at each step,
  took a harness past 30 GB and the ten minutes of a job; with them replaced the group takes under a minute and 2.3 GB.
  The searches are pinned by the unit tests (`only_a_listed_device_of_the_roots_account_approves`: another member's
  device, a device the draft adds, the account key and the root key under a device's id;
  `a_revoked_key_approves_nothing_even_where_the_newest_still_lists_it`), each checked by a mutant. The fixtures are
  leaked, not dropped: their drop runs loops over every list of the definition, which decide nothing. Which device
  names which key, that the lookup is asked under the root's account, and that a revoked key refuses are in the proof.
- Which custody a draft needs (`approval_custody_needed`) is a rule over two whole bodies, held by the unit tests of
  each row of its table, each line checked by a mutant, and by two property tests over generated versions
  (`root_approval/browser_properties.rs`): what a browser approves keeps what a second, plain statement of the rule says,
  and a run of three approvals reaches nothing that one would refuse; the node compares it with the custody of the device the check
  answers.
- The held-approval harnesses use the same replacements, and `held_approval::held_change_digest` answers `c`: the
  canonical text of a held change's fields and its SHA-256 are pinned by the unit tests of `held_approval`
  (`the_digest_is_the_canonical_text_of_the_fields`, `a_held_change_that_differs_in_any_field_is_another_change`) and by
  the vectors (`heldApproval`), which Kotlin, Swift and the web read. `root_approval::check_times` is replaced as
  `check_time` is. What the node does with a taken approval (spent once, under the versions' lock, with the version
  bound) is the TLA+ model's (`HeldOwnerApproval.cfg`) and the node's tests' (`crates/agency-node/tests/held_approvals.rs`).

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

Every harness that runs a loop has an explicit loop-unwinding bound (the two
expiry harnesses run none): 66 for the harnesses that compare keys, enough for the 65-byte key equality loop and its terminating
check, and 10 for the two harnesses of an agent's key, whose paths compare no
key (the signature check, the person's-key rule and the classification are
replaced). Unwinding assertions, overflow checks, and memory checks remain
enabled: hitting the bound is a failed verification, not a proof, so a bound
that is too low fails the harness. The bound is also about memory: at 66 the
second harness of an agent's key needed 21 GB and a 16 GB runner was shut down
under it; at 10 both need under 2 GB and under a minute.

The proofs run as the jobs `area-proofs-kani / proto-kani (completion)`, `proto-kani (chains)`, `proto-kani (recovery-node)`, `proto-kani (recovery-node-refused)`, `proto-kani (approval)` and `proto-kani (desktop-decide)` of `pr.yml` when a change picks the `kani` area (what the
proofs read: the protocol crate, the desktop's crate of decisions and the desktop workspace's manifests, the workspace's `Cargo.toml` and `Cargo.lock`, `.cargo/config.toml`, their groups, their workflow and the
actions it uses, and a line with `#[kani::proof]` added or removed in any Rust file) or when the pull request is a merge train (`train/...`), and `pr-result` counts them: a proof that fails stops the pull request (agency#2013). The harnesses of a group run in one `cargo kani` on parallel
threads (`-j 6`, one for each harness of the largest group): the set-up, the install of the verifier and the compile of the crate are paid once for the group, and the job
lasts as long as its longest harness. `scripts/ci/kani-groups.json` names the crates with harnesses (each with the arguments `cargo kani` builds it with) and the harnesses of each group (each a job of the matrix of `proto-kani.yml`,
`scripts/test/test_kani_groups.py`). Every job first runs
`scripts/ci/kani_groups.py check`, which fails unless every `#[kani::proof]` the repository tracks is in a crate the file names, and each crate's groups name exactly the harnesses it writes, each once (agency#3701), so a new
harness, or a new crate with harnesses, is added to a group in the same pull request or the proofs fail; and it fails unless the output of Kani names each
harness of the group once as checked and says that all of them verified (`kani_groups.py verified`).

Why two groups and not one: all seven harnesses in one job on a hosted 4-CPU runner took 4.8 to 5.0 minutes at the median (5.5 at the 90th percentile; the proof step 169 to 284 s),
since seven solvers and their preparations shared four CPUs. The two harnesses of `completion` are the slowest to solve there
(`completion_requires_a_valid_signature` took 107 to 194 s whichever group it was in, and 174 s in a group of two); the other five prove in about a minute beside each other.
In two jobs, 4 runs on a branch took 119 to 143 s (`chains`) and 149 to 217 s (`completion`), the median of the longest 193 s. A job that holds
`completion_requires_a_valid_signature` stays near three minutes however the others are grouped (measured with two to four groups); going lower asks for a cheaper harness, not for more jobs.

What a harness costs on the loaded thalys runners (jobs of 12/05, medians): the solver and Kani's preparation of the harness (its
`goto-cc` and `goto-instrument` passes, which run again for each harness and are not shared), and a job also spends about 100 s on
the set-up, the install and the compile of the crate, whatever it proves (the last row took 107 to 194 s of solver time on the hosted runners of 12/07, not 14 s).

| Harness | Solver | Preparation (about) | Together |
| --- | --- | --- | --- |
| `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` | 79 s | 55 s | 134 s |
| `chain_cannot_skip_a_version_or_signature_link_signed_by_another` | 49 s | 55 s | 104 s |
| `unit_authority_is_never_root` | 39 s | 45 s | 84 s |
| `agent_unit_authority_is_never_root` | 68 s | 16 s | 84 s |
| `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` | 47 s | 12 s | 59 s |
| `completion_requires_a_valid_signature` | 14 s | 5 s | 19 s |

`a_units_key_changes_no_field_of_the_root`, the two expiry harnesses and the redeem harness of a claim link are not in that
measurement. They are in `completion`, which holds six: alone on one core the first took 103 to 115 s of solver, and each
expiry harness under a second. On a hosted runner, all six side by side, the redeem harness took 223 s,
`message_completion_binds_body_kind_and_key` 215 s, and the job 290 s.

The build of the crate's dependencies under Kani (`target/kani`, one entry for each week) is kept in a cache that only a run of
main saves (`.github/actions/cache-on-main`); a job restores it and compiles the crate itself, so that it builds only what the
cache lacks. Main runs the proofs after every push, which saves it, and by hand
(`gh workflow run proto-kani.yml --ref main`) to renew it, since GitHub drops an entry after seven days without a read. The
verifier is installed in every job and not cached: in twelve runs restoring its 378 MB entry took 17 to 51 s
(24 s the median, 27 s the mean), against 30 to 34 s to install it, a gain too small and too uneven for an entry of that size
in a repository's 10 GB of caches. A new version of
the verifier is a change of `KANI_VERSION` and `KANI_TOOLCHAIN` in `proto-kani.yml` (the toolchain is the name `cargo kani setup`
prints when it installs it).

## Mutation checks

Run each mutation separately, then restore it. A compiler error, timeout, or
unwinding failure is not a killed mutant; the corresponding harness must fail
its property assertion. The two chain harnesses were each run with every one of the six chain mutations
(Kani 0.68.0): the one named fails its assertion and the other verifies, since a signer that is not the account
is refused whatever else is removed, so the other five can only show in the harness whose signer is the account.

| Production mutation | Harness that must fail |
| --- | --- |
| Remove the consecutive-version comparison | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| Remove the previous-digest comparison | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| Check the candidate's root key instead of the current root key | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| Remove the signer/account comparison | `chain_cannot_skip_a_version_or_signature_link_signed_by_another` |
| Remove the org comparison | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| Bypass `next.verify` in root succession | `chain_cannot_skip_a_version_or_signature_link_signed_by_the_account` |
| Return `Root` from unit succession | `unit_authority_is_never_root` |
| Return `Root` or `Unit` from an agent's unit succession | `agent_unit_authority_is_never_root` |
| Turn off the dispatch to an agent's rule in `unit_keys::succession`, or read the delegation from the candidate instead of the current version | `agent_unit_authority_is_never_root` and `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` |
| Take a version of an agent's key that arms (drop the arming refusal in `agent_unit_keys::check_unmarked`), or refuse one that does not arm | `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` |
| Let `verify_root_successor` accept other succession kinds | `unit_authority_is_never_root` |
| Bypass the verification refusal in `Signed::completed` | `message_completion_binds_body_kind_and_key` and `completion_requires_a_valid_signature` |
| Make `claim::proves_key` answer true without verifying, or leave the code out of `claim::redeem_text` | `a_redeem_proves_its_key_only_with_that_keys_signature_over_its_code` |
| Remove the comparison of the root in `unit_keys::check_unmarked` | `a_units_key_changes_no_field_of_the_root` |
| Drop the upper bound of an envelope's life in `is_within_its_life` | `an_envelope_is_taken_exactly_within_its_life` |
| Move the bound of `is_past_its_life` one second later | `an_envelope_is_expired_exactly_after_its_life` |
| Drop the reserved keys, the repeated key or the bound on the number of keys from `org_nodes::proof::keys_fault` | `a_proofs_keys_are_taken_exactly_when_they_are_one_or_two_distinct_and_unreserved` |

The stubs of the agent-key harnesses (`proofs/agent_unit.rs`) are over-approximations, and a wrong stub must make a
harness fail, or the proof says nothing. Each was broken once and run at `unwind(10)` with Kani 0.68.0 (each break fails
the property assertion named, not a compile error or an unwinding failure):

| Stub break | Harness | Failed assertion |
| --- | --- | --- |
| `either_verdict` never arms (the answer ignores the note that says whether the version arms) | `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` | `result.is_err() == arms` |
| `marked` answers `false` (no version is marked by the sequencer) | `agent_unit_authority_is_never_root` | `result.is_ok() == tagged` |
| `marked` answers `false` | `a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm` | `result.is_err() == arms` |

The harness code is compiled only under `cfg(kani)`, so `cargo mutants` makes no mutant of it
(`exclude_globs` in `.cargo/mutants.toml`): Kani and its `kani::cover!` lines are what check it. A harness whose body is
replaced by nothing would still verify, which these breaks do not cover: the diff of a change to `proofs/` is what holds
that.

The message completion harness covers body kind, selected key, and signature binding; it does not prove cryptographic unforgeability.

## Models in Quint

`spec/seat-links/SeatLinks.qnt` is a safety model written in Quint. `scripts/ci/check_tla.py` compiles it with the Quint of
`scripts/ci/check_tla_quint/package-lock.json` (`quint compile --target tlaplus`) and TLC checks the result and each break in
`breaks.json`, as for a TLA+ model; a break edits the Quint and is compiled again. Quint starts Apalache to translate: it
parses, types and translates the model, and it never checks one. The Apalache distribution is fetched once at 0.62.4, refused
unless its SHA-256 is the pinned one, and kept where Quint looks for it, so Quint downloads nothing; a compile that says it did
fails the check. `Apalache.tla` and `Variants.tla`, which the compiled module extends, are kept in `spec/vendor` and the check
fails unless they are the ones in that distribution. A model that needs fairness, liveness or `ENABLED` stays in TLA+.

What `SeatLinks` maps to: `leave` is a version that takes a seat out (`seat_links::end_for_changed_seats`), `host` is a version that
hosts the seat (the claim a browser redeemed stays, as confirmed), `add` is a version that adds a seat. Proved, for two seats: no live
link is of a seat the definition lacks, a confirmed claim is of a hosted member and was redeemed, and no seat is also a member.
Assumed: the two seats stand for every seat, and the signing, the presence prompt and the store are not modelled.
