//! An owner device's approval of a held change is taken exactly when it names this org, this root, the newest version, this
//! handle and the digest of this change's fields, is signed for the held-approval kind by a listed, unrevoked device of the
//! root's account that it names, and is in time. A signature for the draft-approval kind or any other kind is no such
//! approval. The node's table never lets a device approve a version an agent's unit key signed, and never lets a browser
//! approve what puts a key in the org or lets browsers write.
#[cfg(kani)]
use super::root_approval::{
    epoch, listed_device, newest, other_id, other_key, revoked_in_first_place, well_formed,
};
use super::*;
#[cfg(kani)]
use crate::held_approval::{approving_held_device, check_held_approval, rank_needed, HeldApproval};
#[cfg(kani)]
use crate::org::Custody;
#[cfg(kani)]
use crate::root_change::{RootChangeKind, RootChangeRef};
#[cfg(kani)]
use crate::timestamp::Timestamp;

#[cfg(kani)]
kani::stub_set!(
    held_approval_gates,
    stub(std::fmt::format, error_text),
    stub(crate::canonical::canonical_of, canonical),
    stub(Signed::digest, digest),
    stub(PublicKey::verify, held_crypto),
    stub(crate::clock::parse, epoch),
    stub(crate::root_approval::check_times, either_times),
    stub(crate::root_approval::is_once, well_formed),
    stub(crate::held_approval::held_change_digest, change_digest),
    stub(OrgDefinition::device, listed_device),
    stub(crate::root_approval::is_revoked, revoked_in_first_place),
);

#[cfg(kani)]
// Whether the approval is in time, as the verifier picks: the times' arithmetic is `check_times`', pinned by unit tests.
fn either_times(_: &Timestamp, _: &Timestamp, _: time::OffsetDateTime) -> Result<(), String> {
    if kani::any() {
        Ok(())
    } else {
        Err(String::new())
    }
}

#[cfg(kani)]
// The digest of the held change's fields: `c`, for the one change the node holds. Its canonical text and SHA-256 are
// `held_change_text`'s and pinned by unit tests and the vectors.
fn change_digest(_: &RootChangeRef) -> Option<String> {
    Some("c".to_owned())
}

// A signature token names one key and one kind: `o` the owner's device, `b` the other member's device, `r` the root key;
// then `h` for the held-approval kind, `a` for the draft-approval kind and `e` for an envelope. The body's canonical text is
// the fixed `{}`.
fn held_crypto(verifier: &PublicKey, text: &[u8], signature: &str) -> bool {
    let bytes = signature.as_bytes();
    if bytes.len() != 2 {
        return false;
    }
    let key = match bytes[0] {
        b'o' => key(true),
        b'b' => super::root_approval::other_key(),
        b'r' => key(false),
        _ => return false,
    };
    let expected: &[u8] = match bytes[1] {
        b'h' => b"agency/v1/held-approval\n{}",
        b'a' => b"agency/v1/root-approval\n{}",
        b'e' => b"agency/v1/envelope\n{}",
        _ => return false,
    };
    verifier == &key && text == expected
}

#[cfg(kani)]
// The held change: handle `h` of org `a`, of `kind`, with no other field.
fn held(kind: RootChangeKind) -> RootChangeRef {
    RootChangeRef {
        id: "h".to_owned(),
        org: id(),
        kind,
        member: id(),
        label: None,
        device: None,
        key: None,
        key_custody: None,
        team: None,
        epic: None,
        kpi: None,
        replaces: None,
        unit: None,
        value: None,
        by: None,
        weekly_budget_usd: None,
        after: None,
        changes: vec![],
        custody: None,
        what: String::new(),
        received_at: String::new(),
    }
}

#[cfg(kani)]
// What the approval binds, each field the newest version's and this change's or not.
struct Bound {
    is_same_org: bool,
    is_same_root: bool,
    is_same_account: bool,
    is_same_after: bool,
    is_same_digest: bool,
    is_same_handle: bool,
    is_same_change: bool,
}

#[cfg(kani)]
impl Bound {
    fn any() -> Self {
        Self {
            is_same_org: kani::any(),
            is_same_root: kani::any(),
            is_same_account: kani::any(),
            is_same_after: kani::any(),
            is_same_digest: kani::any(),
            is_same_handle: kani::any(),
            is_same_change: kani::any(),
        }
    }

    fn all() -> Self {
        Self {
            is_same_org: true,
            is_same_root: true,
            is_same_account: true,
            is_same_after: true,
            is_same_digest: true,
            is_same_handle: true,
            is_same_change: true,
        }
    }

    fn is_all(&self) -> bool {
        self.is_same_org
            && self.is_same_root
            && self.is_same_account
            && self.is_same_after
            && self.is_same_digest
            && self.is_same_handle
            && self.is_same_change
    }
}

#[cfg(kani)]
fn either(is_this: bool, this: &str, other: &str) -> String {
    if is_this { this } else { other }.to_owned()
}

#[cfg(kani)]
// The approval of change `c` under handle `h`, naming `device`, signed with `token` as `signer`.
fn approval(bound: &Bound, device: Id, signer: Id, token: &str) -> Signed<HeldApproval> {
    let body = HeldApproval {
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
        handle: either(bound.is_same_handle, "h", "g"),
        change: either(bound.is_same_change, "c", "x"),
        after: if bound.is_same_after { 1 } else { 2 },
        after_digest: either(bound.is_same_digest, "p", "q"),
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

// An approval by the owner's own device for the held-approval kind is taken only when each field it binds is the newest
// version's and this change's: another org, root key, account, version number, version digest, handle or change is refused.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(held_approval_gates)]
fn a_held_approval_is_taken_only_for_this_org_root_version_and_change() {
    let bound = Bound::any();
    let newest = Box::leak(Box::new(newest(false, false)));
    let change = Box::leak(Box::new(held(RootChangeKind::SetTalkCustody)));
    let signed = Box::leak(Box::new(approval(&bound, id(), id(), "oh")));
    let result = check_held_approval(newest, change, signed, time::OffsetDateTime::UNIX_EPOCH)
        .map(|device| device.public_key.clone());
    kani::cover!(result.is_ok());
    kani::cover!(bound.is_all() && result.is_err());
    if let Ok(key) = result {
        assert!(bound.is_all());
        assert_eq!(key, super::key(true));
    }
}

// The device that approves is the one the approval names, as its signer, listed under the root's account, unrevoked, and
// whose key signed it for the held-approval kind: another member's device, the root key, a signer it does not name, a
// revoked key, and a signature for the draft-approval kind or an envelope are refused.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(held_approval_gates)]
fn a_held_approval_is_taken_only_by_the_unrevoked_device_of_the_root_it_names() {
    let is_revoked: bool = kani::any();
    let names_owner_device: bool = kani::any();
    let signer_is_named: bool = kani::any();
    let signed_by: u8 = kani::any();
    kani::assume(signed_by < 3);
    let kind: u8 = kani::any();
    kani::assume(kind < 3);
    let device = if names_owner_device { id() } else { other_id() };
    let signer = if signer_is_named {
        device.clone()
    } else {
        Id::parse("c").unwrap()
    };
    let who = ["o", "b", "r"][usize::from(signed_by)];
    let what = ["h", "a", "e"][usize::from(kind)];
    let token = format!("{who}{what}");
    let newest = Box::leak(Box::new(newest(is_revoked, true)));
    let signed = Box::leak(Box::new(approval(&Bound::all(), device, signer, &token)));
    let result =
        approving_held_device(&newest.body, signed).map(|device| device.public_key.clone());
    let is_by_owner_device =
        names_owner_device && signer_is_named && !is_revoked && signed_by == 0 && kind == 0;
    kani::cover!(result.is_ok());
    assert_eq!(result.is_ok(), is_by_owner_device);
    if let Ok(key) = result {
        assert_eq!(key, super::key(true));
    }
}

// The node's table: no device approves a version an agent's unit key signed; nothing below the hardware approves a join, a
// seat's claim, a device added, or letting browsers write; and no kind is approved below a browser.
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn the_table_never_lets_less_than_the_hardware_arm_a_key() {
    let current = newest(false, false).body;
    let kind = match kani::any::<u8>() % 13 {
        0 => RootChangeKind::AddMember,
        1 => RootChangeKind::AddDevice,
        2 => RootChangeKind::RemoveDevice,
        3 => RootChangeKind::RenameDevice,
        4 => RootChangeKind::ClaimSeat,
        5 => RootChangeKind::SetAim,
        6 => RootChangeKind::ClearAim,
        7 => RootChangeKind::SetTarget,
        8 => RootChangeKind::ClearTarget,
        9 => RootChangeKind::SetUnitBudget,
        10 => RootChangeKind::ClearUnitBudget,
        11 => RootChangeKind::UnitChange,
        _ => RootChangeKind::SetTalkCustody,
    };
    let lets_browsers: bool = kani::any();
    let mut change = held(kind);
    change.custody = Some(if lets_browsers {
        vec![Custody::Hardware, Custody::Browser]
    } else {
        vec![Custody::Hardware]
    });
    let needed = rank_needed(&current, &change);
    if kind == RootChangeKind::UnitChange {
        assert!(needed.is_none());
        return;
    }
    let needed = needed.unwrap();
    assert!(needed.rank() >= Custody::Browser.rank());
    let arms = matches!(
        kind,
        RootChangeKind::AddMember | RootChangeKind::AddDevice | RootChangeKind::ClaimSeat
    ) || (kind == RootChangeKind::SetTalkCustody && lets_browsers);
    if arms {
        assert_eq!(needed, Custody::Hardware);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_held_approval_stub_takes_one_key_and_one_kind_for_each_token() {
        let held: &[u8] = b"agency/v1/held-approval\n{}";
        let draft: &[u8] = b"agency/v1/root-approval\n{}";
        assert!(held_crypto(&key(true), held, "oh"));
        assert!(held_crypto(&key(true), draft, "oa"));
        assert!(!held_crypto(&key(true), held, "oa"));
        assert!(!held_crypto(&key(true), draft, "oh"));
        assert!(!held_crypto(&key(false), held, "oh"));
        assert!(held_crypto(&key(false), held, "rh"));
        assert!(held_crypto(
            &super::super::root_approval::other_key(),
            held,
            "bh"
        ));
        for bad in ["", "o", "ohh", "xh", "ox"] {
            assert!(!held_crypto(&key(true), held, bad), "{bad}");
        }
    }
}
