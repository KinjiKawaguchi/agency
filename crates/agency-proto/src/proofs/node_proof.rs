//! The keys a node's proof may name (agency#5153; docs/proto-proofs.md).
use crate::org_nodes::proof::keys_fault;

// The rule reads a key only by equality, so a key is a small number. Up to three keys, one past the most a proof names,
// and up to two keys that stand for something else: each may equal any other. Not `u8`, whose `contains` is a `memchr`
// the verifier takes long over.
#[kani::proof]
#[kani::unwind(5)]
fn a_proofs_keys_are_taken_exactly_when_they_are_one_or_two_distinct_and_unreserved() {
    let keys: [u16; 3] = kani::any();
    let reserved: [u16; 2] = kani::any();
    let (count, held): (usize, usize) = (kani::any(), kani::any());
    kani::assume(count <= keys.len() && held <= reserved.len());
    let (keys, reserved) = (&keys[..count], &reserved[..held]);
    let is_free = |at: usize| !reserved.contains(&keys[at]);
    let expected = match count {
        1 => is_free(0),
        2 => keys[0] != keys[1] && is_free(0) && is_free(1),
        _ => false,
    };
    assert!(keys_fault(keys, reserved).is_none() == expected);
}
