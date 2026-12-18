//! An owner device's approval of a draft is taken exactly when it names this org, this root, the newest version and this draft,
//! is signed for the approval kind by a listed, unrevoked device of the root's account that it names, and is in time.
use super::*;
#[cfg(kani)]
use crate::org::{Device, Person};
#[cfg(kani)]
use crate::root_approval::{approving_device, check_root_approval, HeldDraft, RootApproval};
#[cfg(kani)]
use crate::timestamp::Timestamp;

#[cfg(kani)]
kani::stub_set!(
    approval_gates,
    stub(std::fmt::format, error_text),
    stub(crate::canonical::canonical_of, canonical),
    stub(Signed::digest, digest),
    stub(PublicKey::verify, approval_crypto),
    stub(crate::clock::parse, epoch),
    stub(crate::root_approval::check_time, either_time),
    stub(crate::root_approval::is_once, well_formed),
    stub(OrgDefinition::device, listed_device),
    stub(crate::root_approval::is_revoked, revoked_in_first_place),
);

// Whether the definition revokes the key, for a fixture that revokes at most one key and whose keys are `[n; 65]`, which
// differ in every byte: its list's first key, compared by its first byte. The search of `revoked`, unwound to the bound
// of 66 with a comparison of 65 bytes at each step, was most of the solver's memory.
#[cfg(kani)]
pub(super) fn revoked_in_first_place(definition: &OrgDefinition, key: &PublicKey) -> bool {
    definition
        .revoked
        .first()
        .is_some_and(|revoked| revoked.bytes()[0] == key.bytes()[0])
}

// The definition's lookup of a member's device (`OrgDefinition::device`, also the envelopes' and pinned by their tests),
// read without its search: the fixture's first member is the root's account `a` with the device `a`, the second (when
// there is one) the member `b` with the device `b`. It answers the device the definition lists under that account and id,
// and none for any other pair, as the search does.
#[cfg(kani)]
pub(super) fn listed_device<'a>(
    definition: &'a OrgDefinition,
    account: &Id,
    device: &Id,
) -> Option<(&'a Person, &'a Device)> {
    let at = if account == &id() && device == &id() {
        0
    } else if account == &other_id() && device == &other_id() {
        1
    } else {
        return None;
    };
    let person = definition.people.get(at)?;
    Some((person, person.devices.first()?))
}

// The one-time id's form is `is_once`'s, pinned by unit tests; here every id is well formed.
#[cfg(kani)]
pub(super) fn well_formed(_: &str) -> bool {
    true
}

// A third opaque key: a device of another member.
pub(super) fn other_key() -> PublicKey {
    super::super::PublicKey(super::super::Key::P256([3; 65]))
}

#[cfg(kani)]
// Every time reads as one instant: the times' arithmetic is `check_time`'s, replaced below and pinned by unit tests.
pub(super) fn epoch(_: &str) -> Option<time::OffsetDateTime> {
    Some(time::OffsetDateTime::UNIX_EPOCH)
}

#[cfg(kani)]
// Whether the approval is in time, as the verifier picks.
fn either_time(_: &RootApproval, _: time::OffsetDateTime) -> Result<(), String> {
    if kani::any() {
        Ok(())
    } else {
        Err(String::new())
    }
}

// A signature token names one key and one kind: `o` the owner's device, `b` the other member's device, `r` the root
// key; then `a` for the approval kind and `e` for an envelope. The body's canonical text is the fixed `{}`.
fn approval_crypto(verifier: &PublicKey, text: &[u8], signature: &str) -> bool {
    let bytes = signature.as_bytes();
    if bytes.len() != 2 {
        return false;
    }
    let key = match bytes[0] {
        b'o' => key(true),
        b'b' => other_key(),
        b'r' => key(false),
        _ => return false,
    };
    let expected: &[u8] = match bytes[1] {
        b'a' => b"agency/v1/root-approval\n{}",
        b'e' => b"agency/v1/envelope\n{}",
        _ => return false,
    };
    verifier == &key && text == expected
}

#[cfg(kani)]
pub(super) fn other_id() -> Id {
    Id::parse("b").unwrap()
}

#[cfg(kani)]
pub(super) fn listed(device: Id, public_key: PublicKey) -> Device {
    Device::new(
        device,
        "D".into(),
        public_key,
        Timestamp::parse("Z").unwrap(),
    )
}

#[cfg(kani)]
// The newest version: org `a`, root key one, root account `a`, signed `p` (its digest). The root's account `a` lists the device
// `a` (key two); with `has_other_member`, member `b` lists the device `b` (the other key).
pub(super) fn newest(is_owner_device_revoked: bool, has_other_member: bool) -> SignedOrg {
    let mut newest = document(1, "p", None);
    let owner =
        Person::new(id(), "A", id(), key(false)).with_devices(vec![listed(id(), key(true))]);
    newest.body.people = vec![owner];
    if has_other_member {
        let other = Person::new(other_id(), "B", other_id(), key(false))
            .with_devices(vec![listed(other_id(), other_key())]);
        newest.body.people.push(other);
    }
    if is_owner_device_revoked {
        newest.body.revoked = vec![key(true)];
    }
    newest
}

#[cfg(kani)]
fn either(is_this: bool, this: &str, other: &str) -> String {
    if is_this { this } else { other }.to_owned()
}

#[cfg(kani)]
// What the approval binds, each field the newest version's and this draft's or not.
struct Bound {
    is_same_org: bool,
    is_same_root: bool,
    is_same_account: bool,
    is_same_after: bool,
    is_same_digest: bool,
    is_same_draft: bool,
    is_same_words: bool,
}

#[cfg(kani)]
impl Bound {
    fn all() -> Self {
        Self {
            is_same_org: true,
            is_same_root: true,
            is_same_account: true,
            is_same_after: true,
            is_same_digest: true,
            is_same_draft: true,
            is_same_words: true,
        }
    }

    fn is_all(&self) -> bool {
        self.is_same_org
            && self.is_same_root
            && self.is_same_account
            && self.is_same_after
            && self.is_same_digest
            && self.is_same_draft
            && self.is_same_words
    }
}

#[cfg(kani)]
// The approval of the draft `d` with the words `w`, naming `device`, signed with `token` as `signer`.
fn approval(bound: &Bound, device: Id, signer: Id, token: &str) -> Signed<RootApproval> {
    let body = RootApproval {
        org: if bound.is_same_org { id() } else { other_id() },
        root: if bound.is_same_root {
            key(false)
        } else {
            key(true)
        },
        account: if bound.is_same_account {
            id()
        } else {
            other_id()
        },
        device,
        after: if bound.is_same_after { 1 } else { 2 },
        after_digest: either(bound.is_same_digest, "p", "q"),
        draft: either(bound.is_same_draft, "d", "x"),
        words: either(bound.is_same_words, "w", "x"),
        once: "00112233445566778899aabbccddeeff".to_owned(),
        at: Timestamp::parse("Z").unwrap(),
        ends: Timestamp::parse("Z").unwrap(),
    };
    Signed {
        body,
        signer,
        signature: token.to_owned(),
        unit: None,
        sequence: None,
        note: None,
    }
}

#[cfg(kani)]
// Checks `signed` against `newest` and answers the approving device's key. The two documents are leaked, not dropped: their
// drop runs loops over every list of the definition, which the verifier unwinds to the bound and which decide nothing.
fn check(newest: SignedOrg, signed: Signed<RootApproval>) -> Result<PublicKey, String> {
    let held = HeldDraft {
        draft: "d",
        words: "w",
    };
    let (newest, signed) = (Box::leak(Box::new(newest)), Box::leak(Box::new(signed)));
    check_root_approval(newest, held, signed, time::OffsetDateTime::UNIX_EPOCH)
        .map(|device| device.public_key.clone())
}

// An approval by the owner's own device for the approval kind is taken only when each field it binds is the newest version's and
// this draft's: another org, root key, account, version number, version digest, draft or words is refused.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(approval_gates)]
fn an_approval_is_taken_only_for_this_org_root_version_and_draft() {
    let bound = Bound {
        is_same_org: kani::any(),
        is_same_root: kani::any(),
        is_same_account: kani::any(),
        is_same_after: kani::any(),
        is_same_digest: kani::any(),
        is_same_draft: kani::any(),
        is_same_words: kani::any(),
    };
    let newest = newest(false, false);
    let result = check(newest, approval(&bound, id(), id(), "oa"));
    kani::cover!(result.is_ok());
    kani::cover!(bound.is_all() && result.is_err());
    if result.is_ok() {
        assert!(bound.is_all());
        assert_eq!(result.unwrap(), key(true));
    }
}

// The device that approves is the one the approval names, as its signer, listed under the root's account, and whose key
// signed it for the approval kind: a device the newest version does not list under the root's account, the root key, a signer it
// does not name, and a signature for another kind are refused.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(approval_gates)]
fn an_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names() {
    let is_revoked: bool = kani::any();
    let names_owner_device: bool = kani::any();
    let signer_is_named: bool = kani::any();
    let signed_by: u8 = kani::any();
    kani::assume(signed_by < 3);
    let is_approval_kind: bool = kani::any();
    let device = if names_owner_device { id() } else { other_id() };
    let signer = if signer_is_named {
        device.clone()
    } else {
        Id::parse("c").unwrap()
    };
    let token = match (signed_by, is_approval_kind) {
        (0, true) => "oa",
        (0, false) => "oe",
        (1, true) => "ba",
        (1, false) => "be",
        (_, true) => "ra",
        (_, false) => "re",
    };
    let newest = Box::leak(Box::new(newest(is_revoked, false)));
    let signed = Box::leak(Box::new(approval(&Bound::all(), device, signer, token)));
    let result = approving_device(&newest.body, signed).map(|device| device.public_key.clone());
    let is_by_owner_device =
        names_owner_device && signer_is_named && !is_revoked && signed_by == 0 && is_approval_kind;
    kani::cover!(result.is_ok());
    assert_eq!(result.is_ok(), is_by_owner_device);
    if let Ok(key) = result {
        assert_eq!(key, super::key(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_approval_stub_takes_one_key_and_one_kind_for_each_token() {
        let approval: &[u8] = b"agency/v1/root-approval\n{}";
        let envelope: &[u8] = b"agency/v1/envelope\n{}";
        assert!(approval_crypto(&key(true), approval, "oa"));
        assert!(approval_crypto(&other_key(), approval, "ba"));
        assert!(approval_crypto(&key(false), approval, "ra"));
        assert!(approval_crypto(&key(true), envelope, "oe"));
        assert!(!approval_crypto(&key(true), envelope, "oa"));
        assert!(!approval_crypto(&key(true), approval, "oe"));
        assert!(!approval_crypto(&key(false), approval, "oa"));
        assert!(!approval_crypto(&other_key(), approval, "oa"));
        for bad in ["", "o", "oaa", "xa", "ox"] {
            assert!(!approval_crypto(&key(true), approval, bad), "{bad}");
        }
    }
}
