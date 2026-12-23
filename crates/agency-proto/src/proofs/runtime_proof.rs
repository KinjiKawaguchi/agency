//! A proof on a call that changes a team's work is taken exactly when it has three members, `at` and `id` of their
//! shapes, a call that has a hash, and a signature that the node's key made of the text of the mark, `at`, `id` and
//! that hash, one on each line (`runtime_proof::is_taken`, which `is_proved_by` runs on a proof taken apart). A proof of
//! another number of members, a time or an id of another shape, a call with no hash, or a signature of another key or
//! for another text, is never taken.
use super::*;
use crate::runtime_proof::{is_taken, Refused};

// The shapes of a time and an id are read from fixed words: `t` and `i` are of their shapes, any other is not. What a
// real time or id is, is checked by the tests of `is_proof_time` and `is_proof_id`.
fn time_shape(at: &str) -> bool {
    at == "t"
}

fn id_shape(id: &str) -> bool {
    id == "i"
}

// The signature token `s` verifies under the first key identity, for a text of the mark, a time, an id and a hash, each
// on a line, with the time `t` or `x`, the id `i` or `x` and the hash `h` or none: any other text, one with its lines in
// another order included, is not what the token signs. That the shapes of the time and the id are checked before the
// signature is therefore the gate's own work, not the stub's.
fn crypto(verifier: &PublicKey, message: &[u8], signature: &str) -> bool {
    if signature != "s" || verifier != &super::key(false) {
        return false;
    }
    // The message is read once, by position, and is one of the eight texts the token signs exactly when it is the mark, a line break, `t` or
    // `x`, a line break, `i` or `x`, a line break, and then `h` or nothing: 25 bytes without the hash and 26 with it, each byte fixed or one of
    // two, so that no other text has all of them.
    let mark = b"agency-runtime-op/v1";
    let shape = message.len() == mark.len() + 5 || message.len() == mark.len() + 6;
    shape
        && &message[..mark.len()] == mark
        && message[mark.len()] == b'\n'
        && matches!(message[mark.len() + 1], b't' | b'x')
        && message[mark.len() + 2] == b'\n'
        && matches!(message[mark.len() + 3], b'i' | b'x')
        && message[mark.len() + 4] == b'\n'
        && (message.len() == mark.len() + 5 || message[mark.len() + 5] == b'h')
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::stub(crate::runtime_proof::is_proof_time, time_shape)]
#[kani::stub(crate::runtime_proof::is_proof_id, id_shape)]
#[kani::stub(PublicKey::verify, crypto)]
fn a_proof_is_taken_only_with_three_members_of_their_shapes_that_the_key_signed_for_this_call() {
    let members: usize = kani::any();
    let time_fits: bool = kani::any();
    let id_fits: bool = kani::any();
    let has_hash: bool = kani::any();
    let hash_is_signed: bool = kani::any();
    let signed_by_first: bool = kani::any();
    let first_key: bool = kani::any();
    let hash = if has_hash {
        // The hash of the call is `h`; `o` stands for another call's hash, which the signature does not cover.
        Ok(if hash_is_signed { "h" } else { "o" }.to_owned())
    } else {
        Err(Refused::NotAnInteger)
    };
    let result = is_taken(
        &super::key(!first_key),
        members,
        (
            if time_fits { "t" } else { "x" },
            if id_fits { "i" } else { "x" },
            if signed_by_first { "s" } else { "u" },
        ),
        hash,
    );
    assert_eq!(
        result,
        members == 3
            && time_fits
            && id_fits
            && has_hash
            && hash_is_signed
            && signed_by_first
            && first_key
    );
    kani::cover!(result);
    kani::cover!(members != 3 && time_fits && id_fits && has_hash && hash_is_signed && first_key);
    kani::cover!(members == 3 && time_fits && id_fits && has_hash && !hash_is_signed && first_key);
}
