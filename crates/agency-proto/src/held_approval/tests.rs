//! The approval takes one held change, by one listed device of the root's account, within its time, and nothing else:
//! one test for each field it binds and each device that may not approve, and one for each row of the node's table.
use super::*;
use crate::clock;
use crate::history::{ChangeKind, ChangeSubject, HistoryChange};
use crate::org::{Person, Root};
use crate::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use crate::root_approval::{RootApproval, MOST_APPROVAL_SECONDS};
use crate::AccountKey;

/// A change to an approval, for a test that changes one field at a time.
type ApprovalEdit = Box<dyn Fn(&mut HeldApproval)>;

/// A change to a held change, for a test that changes one field at a time.
type ChangeEdit = Box<dyn Fn(&mut RootChangeRef)>;

const AT: &str = "2026-12-17T12:00:00Z";
const ENDS: &str = "2026-12-17T12:10:00Z";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> time::OffsetDateTime {
    clock::parse("2026-12-17T12:01:00Z").unwrap()
}

fn root_key() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

/// The owner's devices: a phone (hardware, seed 2), a browser (seed 3) and a file key (seed 4).
fn device(seed: u8, label: &str, custody: Custody) -> (AccountKey, Device) {
    let key = AccountKey::from_seed([seed; 32]);
    let listed = Device::new(
        key.public().device_id(),
        label.into(),
        key.public(),
        Timestamp::parse(AT).unwrap(),
    )
    .with_custody(custody);
    (key, listed)
}

fn phone() -> (AccountKey, Device) {
    device(2, "Phone", Custody::Hardware)
}

fn browser() -> (AccountKey, Device) {
    device(3, "Browser", Custody::Browser)
}

fn file() -> (AccountKey, Device) {
    device(4, "Laptop", Custody::File)
}

fn bobs_phone() -> (AccountKey, Device) {
    device(7, "Bob's phone", Custody::Hardware)
}

/// acme, owned by alice with her three devices, and bob with a phone of his own.
fn newest() -> SignedOrg {
    let alice = Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        AccountKey::from_seed([5; 32]).public(),
    )
    .with_devices(vec![phone().1, browser().1, file().1]);
    let bob = Person::new(
        id("bob"),
        "Bob",
        id("bob"),
        AccountKey::from_seed([6; 32]).public(),
    )
    .with_devices(vec![bobs_phone().1]);
    let mut body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root_key().public()),
        AT.into(),
    );
    body.people = vec![alice, bob];
    Signed::sign(Kind::Org, body, id("alice"), &root_key()).unwrap()
}

/// A held change of `kind`, as `/api/me` gives it, with no field but the ones every change has.
fn held_of(kind: RootChangeKind) -> RootChangeRef {
    RootChangeRef {
        id: "h".repeat(43),
        org: id("acme"),
        kind,
        member: id("alice"),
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
        change_details: None,
        custody: None,
        new_kpi: None,
        what: "take the target for \"Activation\" off unit \"App\"".into(),
        received_at: AT.into(),
    }
}

/// A held target taken off a unit: the change most tests approve.
fn held() -> RootChangeRef {
    RootChangeRef {
        unit: Some(id("app")),
        kpi: Some(id("activation")),
        ..held_of(RootChangeKind::ClearTarget)
    }
}

fn approval(newest: &SignedOrg, held: &RootChangeRef, device: &Device) -> HeldApproval {
    HeldApproval {
        org: newest.body.org.clone(),
        root: newest.body.root.public_key.clone(),
        account: newest.body.root.account.clone(),
        device: device.id.clone(),
        handle: held.id.clone(),
        change: held_change_digest(held).unwrap(),
        after: newest.body.version,
        after_digest: newest.digest(),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(AT).unwrap(),
        ends: Timestamp::parse(ENDS).unwrap(),
    }
}

fn signed(body: HeldApproval, key: &AccountKey) -> Signed<HeldApproval> {
    let signer = body.device.clone();
    Signed::sign(Kind::HeldApproval, body, signer, key).unwrap()
}

fn check(
    newest: &SignedOrg,
    held: &RootChangeRef,
    approval: HeldApproval,
    key: &AccountKey,
) -> Result<Id, String> {
    check_held_approval(newest, held, &signed(approval, key), now()).map(|device| device.id.clone())
}

#[test]
fn an_approval_by_a_listed_device_of_the_root_for_this_change_is_taken() {
    let newest = newest();
    let (key, phone) = phone();
    assert_eq!(
        check(&newest, &held(), approval(&newest, &held(), &phone), &key),
        Ok(phone.id)
    );
}

/// Each field the approval binds, changed alone, refuses it.
#[test]
fn an_approval_that_differs_in_any_bound_field_is_refused() {
    let newest = newest();
    let (key, phone) = phone();
    let good = approval(&newest, &held(), &phone);
    let changes: Vec<(&str, ApprovalEdit)> = vec![
        ("org", Box::new(|a| a.org = id("other"))),
        (
            "root",
            Box::new(|a| a.root = AccountKey::from_seed([9; 32]).public()),
        ),
        ("account", Box::new(|a| a.account = id("bob"))),
        ("device", Box::new(|a| a.device = browser().1.id)),
        ("handle", Box::new(|a| a.handle = "g".repeat(43))),
        ("change", Box::new(|a| a.change = "0".repeat(64))),
        ("after", Box::new(|a| a.after += 1)),
        ("afterDigest", Box::new(|a| a.after_digest = "0".repeat(64))),
        ("once", Box::new(|a| a.once = "not hex".into())),
        (
            "ends",
            Box::new(|a| a.ends = Timestamp::parse("2026-12-17T12:00:30Z").unwrap()),
        ),
        (
            "at",
            Box::new(|a| a.at = Timestamp::parse("2026-12-17T12:05:00Z").unwrap()),
        ),
    ];
    for (field, change) in changes {
        let mut one = good.clone();
        change(&mut one);
        assert!(
            check(&newest, &held(), one, &key).is_err(),
            "{field} changed alone is taken"
        );
    }
}

/// Each field of the held change, changed alone on the node's side, makes an approval of the change as it was another
/// change's: the device approved the fields it showed, and the node signs only the change whose fields those are.
#[test]
fn a_held_change_that_differs_in_any_field_is_another_change() {
    let newest = newest();
    let (key, phone) = phone();
    let approved = approval(&newest, &held(), &phone);
    let changes: Vec<(&str, ChangeEdit)> = vec![
        ("org", Box::new(|c| c.org = id("other"))),
        ("kind", Box::new(|c| c.kind = RootChangeKind::SetTarget)),
        ("member", Box::new(|c| c.member = id("bob"))),
        ("label", Box::new(|c| c.label = Some("Phone".into()))),
        ("device", Box::new(|c| c.device = Some(id("d")))),
        ("key", Box::new(|c| c.key = Some(root_key().public()))),
        (
            "keyCustody",
            Box::new(|c| c.key_custody = Some(Custody::Hardware)),
        ),
        ("team", Box::new(|c| c.team = Some(id("app")))),
        ("epic", Box::new(|c| c.epic = Some("app#1".into()))),
        ("kpi", Box::new(|c| c.kpi = Some(id("revenue")))),
        ("replaces", Box::new(|c| c.replaces = Some(id("revenue")))),
        ("unit", Box::new(|c| c.unit = Some(id("ops")))),
        (
            "weeklyBudgetUsd",
            Box::new(|c| c.weekly_budget_usd = Some(1)),
        ),
        ("after", Box::new(|c| c.after = Some(1))),
        ("changes", Box::new(|c| c.changes = vec!["x".into()])),
        (
            "custody",
            Box::new(|c| c.custody = Some(vec![Custody::Browser])),
        ),
        ("newKpi", Box::new(|c| c.new_kpi = Some(signups()))),
    ];
    for (field, change) in changes {
        let mut other = held();
        change(&mut other);
        assert!(
            check(&newest, &other, approved.clone(), &key).is_err(),
            "{field} changed on the node is taken"
        );
    }
}

/// A change held for another org is never taken on an approval of this org, though the approval names its handle and
/// the digest of its very fields: the approval's org and the change's are the same, or it is refused.
#[test]
fn a_change_of_another_org_is_never_taken_on_this_orgs_approval() {
    let newest = newest();
    let (key, phone) = phone();
    let elsewhere = RootChangeRef {
        org: id("beta"),
        ..held()
    };
    let approval = approval(&newest, &elsewhere, &phone);
    assert_eq!(approval.org, id("acme"));
    assert_eq!(
        check(&newest, &elsewhere, approval, &key),
        Err("the approval is for a change of another org".into())
    );
}

/// The words and the time it came are not bound: a client words a change from its fields, and the node may word it
/// again, so neither moves the digest.
#[test]
fn the_words_and_when_it_came_are_not_bound() {
    let newest = newest();
    let (key, phone) = phone();
    let approved = approval(&newest, &held(), &phone);
    let reworded = RootChangeRef {
        what: "other words".into(),
        received_at: "2026-12-17T11:00:00Z".into(),
        ..held()
    };
    assert_eq!(check(&newest, &reworded, approved, &key), Ok(phone.id));
}

#[test]
fn an_approval_after_an_older_head_is_refused() {
    let older = newest();
    let (key, phone) = phone();
    let approved = approval(&older, &held(), &phone);
    let next = OrgDefinition::successor_of(&older, AT.into());
    let newer = Signed::sign(Kind::Org, next, id("alice"), &root_key()).unwrap();
    assert!(check(&newer, &held(), approved, &key).is_err());
}

#[test]
fn only_a_listed_unrevoked_device_of_the_roots_account_approves() {
    let newest = newest();
    let (bob_key, bob_phone) = bobs_phone();
    assert!(
        check(
            &newest,
            &held(),
            approval(&newest, &held(), &bob_phone),
            &bob_key
        )
        .is_err(),
        "another member's device"
    );
    let (stranger_key, stranger) = device(8, "Stranger", Custody::Hardware);
    assert!(
        check(
            &newest,
            &held(),
            approval(&newest, &held(), &stranger),
            &stranger_key
        )
        .is_err(),
        "a device no one lists"
    );
    let mut revoked = newest.clone();
    revoked.body.revoked = vec![phone().1.public_key];
    let (key, phone) = phone();
    assert!(
        check(&revoked, &held(), approval(&revoked, &held(), &phone), &key).is_err(),
        "a revoked key"
    );
}

#[test]
fn an_approval_signed_by_another_key_than_the_device_it_names_is_refused() {
    let newest = newest();
    let (phone_key, phone) = phone();
    let (browser_key, _) = browser();
    assert!(check(
        &newest,
        &held(),
        approval(&newest, &held(), &phone),
        &browser_key
    )
    .is_err());
    let mut renamed = signed(approval(&newest, &held(), &phone), &phone_key);
    renamed.signer = browser().1.id;
    assert!(check_held_approval(&newest, &held(), &renamed, now()).is_err());
}

/// A signature over the same bytes for another kind is no approval of a held change, and the reverse.
#[test]
fn a_signature_for_another_kind_is_no_approval_and_the_reverse() {
    let newest = newest();
    let (key, phone) = phone();
    let body = approval(&newest, &held(), &phone);
    for other in [Kind::RootApproval, Kind::Envelope, Kind::Device, Kind::Org] {
        let forged = Signed::sign(other, body.clone(), phone.id.clone(), &key).unwrap();
        assert!(
            check_held_approval(&newest, &held(), &forged, now()).is_err(),
            "{other:?}"
        );
    }
    let approved = signed(body, &key);
    assert!(!approved.verify(Kind::RootApproval, &phone.public_key));
    assert!(!approved.verify(Kind::Envelope, &phone.public_key));
    assert!(approved.verify(Kind::HeldApproval, &phone.public_key));
}

#[test]
fn an_approval_out_of_its_time_is_refused() {
    let newest = newest();
    let (key, phone) = phone();
    let cases = [
        ("ended", AT, "2026-12-17T12:01:00Z"),
        (
            "made ahead of the skew",
            "2026-12-17T12:02:01Z",
            "2026-12-17T12:05:00Z",
        ),
        (
            "ends before it is made",
            "2026-12-17T12:01:50Z",
            "2026-12-17T12:01:30Z",
        ),
        ("lives too long", AT, "2026-12-17T12:10:01Z"),
    ];
    for (why, at, ends) in cases {
        let mut one = approval(&newest, &held(), &phone);
        one.at = Timestamp::parse(at).unwrap();
        one.ends = Timestamp::parse(ends).unwrap();
        assert!(check(&newest, &held(), one, &key).is_err(), "{why}");
    }
    let mut longest = approval(&newest, &held(), &phone);
    longest.ends = Timestamp::parse(&clock::format(
        clock::parse(AT).unwrap() + time::Duration::seconds(MOST_APPROVAL_SECONDS),
    ))
    .unwrap();
    assert!(
        check(&newest, &held(), longest, &key).is_ok(),
        "the longest life"
    );
}

#[test]
fn the_digest_is_the_canonical_text_of_the_fields() {
    let text = held_change_text(&held()).unwrap();
    assert!(!text.contains("what"), "{text}");
    assert!(!text.contains("receivedAt"), "{text}");
    assert!(text.starts_with("{\"id\":"), "{text}");
    assert_eq!(
        held_change_digest(&held()),
        Some(crate::digest::sha256_hex(text.as_bytes()))
    );
}

/// The lines of a held version as fields are not in the digest, which stays the one of the same change without them; its
/// sentences are, each of them.
#[test]
fn the_digest_binds_each_sentence_of_a_held_version_and_not_their_fields() {
    let plain = RootChangeRef {
        changes: vec!["add member bob (Bob)".into(), "remove seat dan".into()],
        ..held_of(RootChangeKind::UnitChange)
    };
    let with_fields = RootChangeRef {
        change_details: Some(vec![
            HistoryChange::new(ChangeKind::Added, ChangeSubject::Member),
            HistoryChange::new(ChangeKind::Removed, ChangeSubject::Seat),
        ]),
        ..plain.clone()
    };
    assert_eq!(
        held_change_text(&with_fields).unwrap(),
        held_change_text(&plain).unwrap()
    );
    for left_out in 0..plain.changes.len() {
        let mut fewer = with_fields.clone();
        fewer.changes.remove(left_out);
        assert_ne!(held_change_digest(&fewer), held_change_digest(&plain));
    }
}

/// Every row of the node's table.
#[test]
fn the_table_says_what_custody_approves_each_kind() {
    let current = newest().body;
    let hardware = Some(Custody::Hardware);
    let browser = Some(Custody::Browser);
    let rows: Vec<(RootChangeKind, Option<Custody>)> = vec![
        (RootChangeKind::UnitChange, None),
        (RootChangeKind::AddMember, hardware),
        (RootChangeKind::ClaimSeat, hardware),
        (RootChangeKind::AddDevice, hardware),
        (RootChangeKind::SetAim, browser),
        (RootChangeKind::ClearAim, browser),
        (RootChangeKind::SetTarget, browser),
        (RootChangeKind::ClearTarget, browser),
        (RootChangeKind::SetUnitBudget, browser),
        (RootChangeKind::ClearUnitBudget, browser),
        (RootChangeKind::AddKpi, None),
    ];
    for (kind, needed) in rows {
        assert_eq!(rank_needed(&current, &held_of(kind)), needed, "{kind:?}");
    }
}

#[test]
fn letting_browsers_write_needs_the_hardware_and_taking_them_out_a_browser() {
    let current = newest().body;
    let talk = |custody: Option<Vec<Custody>>| RootChangeRef {
        team: Some(id("app")),
        custody,
        ..held_of(RootChangeKind::SetTalkCustody)
    };
    assert_eq!(
        rank_needed(
            &current,
            &talk(Some(vec![Custody::Hardware, Custody::Browser]))
        ),
        Some(Custody::Hardware)
    );
    assert_eq!(rank_needed(&current, &talk(None)), Some(Custody::Hardware));
    assert_eq!(
        rank_needed(&current, &talk(Some(vec![Custody::Hardware]))),
        Some(Custody::Browser)
    );
}

/// Removing or renaming a device needs at least that device's custody, and never less than a browser.
#[test]
fn removing_or_renaming_a_device_needs_at_least_its_custody() {
    let current = newest().body;
    for kind in [RootChangeKind::RemoveDevice, RootChangeKind::RenameDevice] {
        let touching = |device: Id| RootChangeRef {
            device: Some(device),
            ..held_of(kind)
        };
        assert_eq!(
            rank_needed(&current, &touching(phone().1.id)),
            Some(Custody::Hardware),
            "{kind:?} of the phone"
        );
        assert_eq!(
            rank_needed(&current, &touching(browser().1.id)),
            Some(Custody::Browser),
            "{kind:?} of the browser"
        );
        assert_eq!(
            rank_needed(&current, &touching(file().1.id)),
            Some(Custody::Browser),
            "{kind:?} of the file key"
        );
        assert_eq!(
            rank_needed(&current, &touching(id("gone"))),
            Some(Custody::Hardware),
            "{kind:?} of a device not listed"
        );
        let of_bob = RootChangeRef {
            member: id("bob"),
            ..touching(phone().1.id)
        };
        assert_eq!(
            rank_needed(&current, &of_bob),
            Some(Custody::Hardware),
            "{kind:?} of a device listed under another member"
        );
    }
}

/// An approval of a draft and an approval of a held change are told apart by their kind line even over equal text.
#[test]
fn a_draft_approval_is_no_held_approval() {
    let (key, phone) = phone();
    let newest = newest();
    let draft = RootApproval {
        org: newest.body.org.clone(),
        root: newest.body.root.public_key.clone(),
        account: newest.body.root.account.clone(),
        device: phone.id.clone(),
        after: newest.body.version,
        after_digest: newest.digest(),
        draft: "0".repeat(64),
        words: "0".repeat(64),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(AT).unwrap(),
        ends: Timestamp::parse(ENDS).unwrap(),
    };
    let signed_draft = Signed::sign(Kind::RootApproval, draft, phone.id.clone(), &key).unwrap();
    let text = held_approval_signing_text(&approval(&newest, &held(), &phone)).unwrap();
    assert!(text.starts_with(b"agency/v1/held-approval\n"));
    assert!(!phone.public_key.verify(&text, &signed_draft.signature));
}

fn signups() -> Kpi {
    Kpi {
        id: id("signups"),
        label: "Sign-ups".into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Count,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

/// Every held kind, each list of `setTalkCustody`: no device approves a version an agent's unit key signed or a new KPI,
/// nothing below a browser approves anything, and nothing below the hardware approves what puts a key in the org or lets
/// browsers write.
/// The kinds are a closed list, so this is the whole of the table: a kind added fails to compile in `every_kind` until it
/// is listed here and in the table.
#[test]
fn every_kind_is_in_the_table_and_none_arms_below_the_hardware() {
    fn every_kind(kind: RootChangeKind) -> RootChangeKind {
        match kind {
            RootChangeKind::AddMember
            | RootChangeKind::AddDevice
            | RootChangeKind::RemoveDevice
            | RootChangeKind::RenameDevice
            | RootChangeKind::ClaimSeat
            | RootChangeKind::SetAim
            | RootChangeKind::ClearAim
            | RootChangeKind::SetTarget
            | RootChangeKind::ClearTarget
            | RootChangeKind::SetUnitBudget
            | RootChangeKind::ClearUnitBudget
            | RootChangeKind::UnitChange
            | RootChangeKind::SetTalkCustody
            | RootChangeKind::AddKpi => kind,
        }
    }
    let kinds = [
        RootChangeKind::AddMember,
        RootChangeKind::AddDevice,
        RootChangeKind::RemoveDevice,
        RootChangeKind::RenameDevice,
        RootChangeKind::ClaimSeat,
        RootChangeKind::SetAim,
        RootChangeKind::ClearAim,
        RootChangeKind::SetTarget,
        RootChangeKind::ClearTarget,
        RootChangeKind::SetUnitBudget,
        RootChangeKind::ClearUnitBudget,
        RootChangeKind::UnitChange,
        RootChangeKind::SetTalkCustody,
        RootChangeKind::AddKpi,
    ];
    let current = newest().body;
    let devices = [
        None,
        Some(phone().1.id),
        Some(browser().1.id),
        Some(file().1.id),
    ];
    let lists = [
        None,
        Some(vec![Custody::Hardware]),
        Some(vec![Custody::Hardware, Custody::Browser]),
    ];
    for kind in kinds.map(every_kind) {
        for device in &devices {
            for custody in &lists {
                let change = RootChangeRef {
                    device: device.clone(),
                    custody: custody.clone(),
                    ..held_of(kind)
                };
                let unbound = RootChangeRef {
                    change_details: Some(vec![]),
                    ..change.clone()
                };
                assert_eq!(
                    rank_needed(&current, &unbound),
                    None,
                    "{kind:?} with fields that no approval binds"
                );
                let needed = rank_needed(&current, &change);
                if matches!(kind, RootChangeKind::UnitChange | RootChangeKind::AddKpi) {
                    assert_eq!(needed, None, "{kind:?}");
                    continue;
                }
                let needed = needed.unwrap_or_else(|| panic!("{kind:?} is in the table"));
                assert!(needed.rank() >= Custody::Browser.rank(), "{kind:?}");
                let lets_browsers = custody
                    .as_ref()
                    .is_none_or(|list| list.contains(&Custody::Browser));
                let arms = matches!(
                    kind,
                    RootChangeKind::AddMember
                        | RootChangeKind::AddDevice
                        | RootChangeKind::ClaimSeat
                ) || (kind == RootChangeKind::SetTalkCustody && lets_browsers);
                if arms {
                    assert_eq!(needed, Custody::Hardware, "{kind:?} {custody:?}");
                }
            }
        }
    }
}
