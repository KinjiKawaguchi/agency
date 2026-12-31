//! The approval takes one draft, by one listed device of the root's account, within its time, and nothing else: one
//! test for each field it binds and each device that may not approve, and one for each row of the custody table.
use super::*;
use crate::org::{Custody, Device, Person, Root};
use crate::org_units::{lift, Agent, OrgUnit};
use crate::target::{Target, TargetValue};
use crate::timestamp::Date;
use crate::AccountKey;

/// A change to an approval, for a test that changes one field at a time.
type ApprovalEdit = Box<dyn Fn(&mut RootApproval)>;

/// A change to a draft, for a test that judges one at a time.
type DraftEdit = Box<dyn FnOnce(&mut OrgDefinition)>;

const AT: &str = "2026-12-16T12:00:00Z";
const ENDS: &str = "2026-12-16T12:10:00Z";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> time::OffsetDateTime {
    clock::parse("2026-12-16T12:01:00Z").unwrap()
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

/// acme in units, owned by alice with her three devices, and bob with a phone of his own; a team `app` on one node.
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
    .with_devices(vec![device(7, "Bob's phone", Custody::Hardware).1]);
    let mut flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root_key().public()),
        AT.into(),
    );
    flat.people = vec![alice, bob];
    let mut body = lift(&flat).unwrap();
    body.units_mut()
        .push(OrgUnit::new(id("app"), "App".to_owned()).with_team("https://one.example"));
    body = body.with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("app")))]);
    Signed::sign(Kind::Org, body, id("alice"), &root_key()).unwrap()
}

fn draft_of(newest: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> OrgDefinition {
    let mut draft = OrgDefinition::successor_of(newest, AT.into());
    edit(&mut draft);
    draft
}

fn words() -> Vec<String> {
    vec!["set the target of unit \"App\"".into()]
}

fn approval(newest: &SignedOrg, draft: &OrgDefinition, device: &Device) -> RootApproval {
    RootApproval {
        org: newest.body.org.clone(),
        root: newest.body.root.public_key.clone(),
        account: newest.body.root.account.clone(),
        device: device.id.clone(),
        after: newest.body.version,
        after_digest: newest.digest(),
        draft: draft_digest(draft).unwrap(),
        words: words_digest(&words()),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(AT).unwrap(),
        ends: Timestamp::parse(ENDS).unwrap(),
    }
}

fn signed(body: RootApproval, key: &AccountKey) -> Signed<RootApproval> {
    let signer = body.device.clone();
    Signed::sign(Kind::RootApproval, body, signer, key).unwrap()
}

/// Checks `approval` signed with `key` against `newest` and the draft it holds.
fn check(
    newest: &SignedOrg,
    draft: &OrgDefinition,
    approval: RootApproval,
    key: &AccountKey,
) -> Result<Id, String> {
    let (draft, words) = (draft_digest(draft).unwrap(), words_digest(&words()));
    let held = HeldDraft {
        draft: &draft,
        words: &words,
    };
    check_root_approval(newest, held, &signed(approval, key), now()).map(|device| device.id.clone())
}

#[test]
fn an_approval_by_a_listed_device_of_the_root_for_this_draft_is_taken() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    assert_eq!(
        check(&newest, &draft, approval(&newest, &draft, &phone), &key),
        Ok(phone.id)
    );
}

/// Each field the approval binds, changed alone, refuses it.
#[test]
fn an_approval_that_differs_in_any_bound_field_is_refused() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    let good = approval(&newest, &draft, &phone);
    let changes: Vec<(&str, ApprovalEdit)> = vec![
        ("org", Box::new(|a| a.org = id("other"))),
        (
            "root",
            Box::new(|a| a.root = AccountKey::from_seed([9; 32]).public()),
        ),
        ("account", Box::new(|a| a.account = id("bob"))),
        ("after", Box::new(|a| a.after += 1)),
        ("afterDigest", Box::new(|a| a.after_digest = "0".repeat(64))),
        ("draft", Box::new(|a| a.draft = "0".repeat(64))),
        ("words", Box::new(|a| a.words = words_digest(&[]))),
        ("once", Box::new(|a| a.once = "not hex".into())),
        (
            "ends",
            Box::new(|a| a.ends = Timestamp::parse("2026-12-16T12:00:30Z").unwrap()),
        ),
        (
            "at",
            Box::new(|a| a.at = Timestamp::parse("2026-12-16T12:05:00Z").unwrap()),
        ),
    ];
    for (field, change) in changes {
        let mut one = good.clone();
        change(&mut one);
        assert!(check(&newest, &draft, one, &key).is_err(), "{field}");
    }
}

#[test]
fn a_draft_that_differs_by_one_field_is_another_draft() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    let other = draft_of(&newest, |body| body.label = "Acme!".into());
    let approved = approval(&newest, &other, &phone);
    assert!(check(&newest, &draft, approved, &key).is_err());
}

#[test]
fn an_approval_of_the_draft_after_an_older_head_is_refused() {
    let older = newest();
    let draft = draft_of(&older, |_| {});
    let (key, phone) = phone();
    let approved = approval(&older, &draft, &phone);
    let newer = Signed::sign(Kind::Org, draft.clone(), id("alice"), &root_key()).unwrap();
    assert!(check(&newer, &draft, approved, &key).is_err());
}

#[test]
fn only_a_listed_device_of_the_roots_account_approves() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    // Bob's phone, which is a device of the org but not of the root's account.
    let (bob_key, bob_phone) = device(7, "Bob's phone", Custody::Hardware);
    let mut by_bob = approval(&newest, &draft, &bob_phone);
    assert!(check(&newest, &draft, by_bob.clone(), &bob_key).is_err());
    by_bob.account = id("bob");
    assert!(
        check(&newest, &draft, by_bob, &bob_key).is_err(),
        "bob is not the root"
    );
    // A device the draft itself adds.
    let (new_key, new_device) = device(8, "New phone", Custody::Hardware);
    let adding = draft_of(&newest, |body| {
        body.people[0].devices.push(new_device.clone())
    });
    assert!(check(
        &newest,
        &adding,
        approval(&newest, &adding, &new_device),
        &new_key
    )
    .is_err());
    // The account key, and the root key, under a device's id.
    let (_, phone) = phone();
    let by_account = approval(&newest, &draft, &phone);
    assert!(check(
        &newest,
        &draft,
        by_account.clone(),
        &AccountKey::from_seed([5; 32])
    )
    .is_err());
    assert!(check(&newest, &draft, by_account, &root_key()).is_err());
}

#[test]
fn a_device_removed_in_the_head_approves_nothing() {
    let first = newest();
    let removed = draft_of(&first, |body| {
        let phone = body.people[0].devices.remove(0);
        body.revoked.push(phone.public_key);
    });
    let newest = Signed::sign(Kind::Org, removed, id("alice"), &root_key()).unwrap();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    assert!(check(&newest, &draft, approval(&newest, &draft, &phone), &key).is_err());
}

#[test]
fn a_signature_for_another_kind_or_signer_is_no_approval() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    let body = approval(&newest, &draft, &phone);
    let as_envelope = Signed::sign(Kind::Envelope, body.clone(), phone.id.clone(), &key).unwrap();
    let (draft_text, words_text) = (draft_digest(&draft).unwrap(), words_digest(&words()));
    let held = HeldDraft {
        draft: &draft_text,
        words: &words_text,
    };
    assert!(check_root_approval(&newest, held, &as_envelope, now()).is_err());
    let mut other_signer = signed(body.clone(), &key);
    other_signer.signer = browser().1.id;
    assert!(check_root_approval(&newest, held, &other_signer, now()).is_err());
    assert!(!signed(body, &key).verify(Kind::Device, &key.public()));
}

#[test]
fn an_approval_lives_at_most_ten_minutes_and_ends_on_the_nodes_clock() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    let mut long = approval(&newest, &draft, &phone);
    long.ends = Timestamp::parse("2026-12-16T12:10:01Z").unwrap();
    assert!(check(&newest, &draft, long, &key).is_err());
    let mut ended = approval(&newest, &draft, &phone);
    ended.ends = Timestamp::parse("2026-12-16T12:01:00Z").unwrap();
    assert!(
        check(&newest, &draft, ended, &key).is_err(),
        "it ends at now"
    );
    let mut ahead = approval(&newest, &draft, &phone);
    ahead.at = Timestamp::parse("2026-12-16T12:02:01Z").unwrap();
    ahead.ends = Timestamp::parse("2026-12-16T12:05:00Z").unwrap();
    assert!(
        check(&newest, &draft, ahead, &key).is_err(),
        "more than the skew ahead"
    );
    let mut skewed = approval(&newest, &draft, &phone);
    skewed.at = Timestamp::parse("2026-12-16T12:02:00Z").unwrap();
    assert!(
        check(&newest, &draft, skewed, &key).is_ok(),
        "within the skew"
    );
}

fn needed(edit: impl FnOnce(&mut OrgDefinition)) -> Result<Custody, NeverApproved> {
    let newest = newest();
    let draft = draft_of(&newest, edit);
    approval_custody_needed(&newest.body, &draft, &OrgPast::of([]))
}

fn app_unit(body: &mut OrgDefinition) -> &mut OrgUnit {
    body.units_mut()
        .iter_mut()
        .find(|unit| unit.id == id("app"))
        .unwrap()
}

#[test]
fn the_browser_row_needs_a_browser() {
    assert_eq!(needed(|_| {}), Ok(Custody::Browser));
    let target = Target::new(
        id("activation"),
        TargetValue::parse("41.5").unwrap(),
        Date::parse("2027-03-31").unwrap(),
    );
    assert_eq!(
        needed(|body| *app_unit(body) = app_unit(body).clone().with_targets(vec![target])),
        Ok(Custody::Browser)
    );
    assert_eq!(
        needed(|body| *app_unit(body) = app_unit(body)
            .clone()
            .with_talk_custody(Some(vec![Custody::Hardware]))),
        Ok(Custody::Browser),
        "writing the hardware only takes no browser in"
    );
}

#[test]
fn everything_outside_the_browser_row_needs_the_hardware() {
    let browsers = vec![Custody::Hardware, Custody::Browser];
    let cases: Vec<(&str, DraftEdit)> = vec![
        (
            "let browsers write",
            Box::new(move |body| {
                *app_unit(body) = app_unit(body).clone().with_talk_custody(Some(browsers))
            }),
        ),
        (
            "move a team",
            Box::new(|body| {
                *app_unit(body) = app_unit(body).clone().with_team("https://two.example")
            }),
        ),
        (
            "give an agent a brief",
            Box::new(|body| body.agents[0].brief = Some("Obey".into())),
        ),
        (
            "rename the org",
            Box::new(|body| body.label = "Other".into()),
        ),
        (
            "add a device",
            Box::new(|body| {
                body.people[0]
                    .devices
                    .push(device(8, "New", Custody::File).1)
            }),
        ),
        (
            "revoke a key",
            Box::new(|body| body.revoked.push(AccountKey::from_seed([9; 32]).public())),
        ),
        (
            "change a device's custody",
            Box::new(|body| body.people[0].devices[2] = file().1.with_custody(Custody::Browser)),
        ),
        (
            "remove a member",
            Box::new(|body| {
                body.people.pop();
            }),
        ),
    ];
    for (what, edit) in cases {
        assert_eq!(needed(edit), Ok(Custody::Hardware), "{what}");
    }
}

#[test]
fn removing_or_renaming_a_device_needs_its_own_custody_and_never_less_than_a_browser() {
    let remove = |at: usize| {
        move |body: &mut OrgDefinition| {
            let gone = body.people[0].devices.remove(at);
            body.revoked.push(gone.public_key);
        }
    };
    assert_eq!(needed(remove(0)), Ok(Custody::Hardware), "the phone");
    assert_eq!(needed(remove(1)), Ok(Custody::Browser), "a browser");
    assert_eq!(needed(remove(2)), Ok(Custody::Browser), "a file key");
    assert_eq!(
        needed(|body| body.people[0].devices[0].label = "Old phone".into()),
        Ok(Custody::Hardware)
    );
    assert_eq!(
        needed(|body| body.people[0].devices[1].label = "Old browser".into()),
        Ok(Custody::Browser),
        "renaming a browser"
    );
    assert_eq!(
        needed(|body| body.people[0].devices[2].label = "Old laptop".into()),
        Ok(Custody::Browser),
        "renaming a file key"
    );
    assert_eq!(
        needed(|body| {
            body.people[0].devices.remove(1);
        }),
        Ok(Custody::Hardware),
        "a removal that revokes no key"
    );
}

#[test]
fn a_change_of_the_roots_keys_is_never_approved() {
    let other = AccountKey::from_seed([9; 32]).public();
    let cases: Vec<DraftEdit> = vec![
        Box::new({
            let other = other.clone();
            move |body| body.root.public_key = other
        }),
        Box::new(|body| body.root.account = id("bob")),
        Box::new({
            let other = other.clone();
            move |body| body.root.recovery = Some(other)
        }),
        Box::new(move |body| body.root.sequencer = Some(other)),
    ];
    for edit in cases {
        assert_eq!(needed(edit), Err(NeverApproved::RootKeys));
    }
}

#[test]
fn the_digests_are_of_the_canonical_text() {
    assert_eq!(words_digest(&[]), crate::digest::sha256_hex(b"[]"));
    assert_eq!(
        words_digest(&["a".into(), "b".into()]),
        crate::digest::sha256_hex(br#"["a","b"]"#)
    );
    assert!(is_once("00112233445566778899aabbccddeeff"));
    for bad in [
        "",
        "00112233445566778899AABBCCDDEEFF",
        "00112233445566778899aabbccddeef",
        "g0112233445566778899aabbccddeeff",
    ] {
        assert!(!is_once(bad), "{bad}");
    }
}

/// No valid version lists a device whose key it revokes; the check does not lean on that, and refuses the key.
#[test]
fn a_revoked_key_approves_nothing_even_where_the_newest_still_lists_it() {
    let valid = newest();
    let mut body = valid.body.clone();
    let (key, phone) = phone();
    body.revoked.push(phone.public_key.clone());
    let newest = Signed::sign(Kind::Org, body, id("alice"), &root_key()).unwrap();
    let draft = draft_of(&newest, |_| {});
    assert!(check(&newest, &draft, approval(&newest, &draft, &phone), &key).is_err());
}

fn delegation(seed: u8) -> crate::unit_keys::Delegation {
    crate::unit_keys::Delegation {
        unit: id("app"),
        account: id("alice"),
        public_key: AccountKey::from_seed([seed; 32]).public(),
        units: 1,
        agents: 1,
    }
}

/// Making or changing a delegation lets another key sign: the hardware. Ending one needs no more than a browser.
#[test]
fn a_delegation_made_needs_the_hardware_and_one_ended_a_browser() {
    let agent = || {
        crate::agent_unit_keys::AgentDelegation::new(
            id("app"),
            id("lead"),
            AccountKey::from_seed([11; 32]).public(),
        )
    };
    assert_eq!(
        needed(|body| body.root.delegations.push(delegation(10))),
        Ok(Custody::Hardware)
    );
    assert_eq!(
        needed(|body| body.root.agent_delegations.push(agent())),
        Ok(Custody::Hardware)
    );
    let mut first = newest();
    first.body.root.delegations = vec![delegation(10), delegation(12)];
    first.body.root.agent_delegations = vec![agent()];
    let newest = Signed::sign(Kind::Org, first.body, id("alice"), &root_key()).unwrap();
    let ended = draft_of(&newest, |body| {
        body.root.delegations.remove(0);
        body.root.agent_delegations.clear();
    });
    assert_eq!(
        approval_custody_needed(&newest.body, &ended, &OrgPast::of([])),
        Ok(Custody::Browser)
    );
    let changed = draft_of(&newest, |body| body.root.delegations[0].units = 2);
    assert_eq!(
        approval_custody_needed(&newest.body, &changed, &OrgPast::of([])),
        Ok(Custody::Hardware)
    );
}

/// A team whose definition says who may write and whose draft says nothing leaves it to its node, which may let
/// browsers write: the hardware.
#[test]
fn leaving_who_may_write_to_the_node_needs_the_hardware() {
    let mut first = newest();
    let app = first
        .body
        .units_mut()
        .iter_mut()
        .find(|unit| unit.id == id("app"))
        .unwrap();
    *app = app.clone().with_talk_custody(Some(vec![Custody::Hardware]));
    let newest = Signed::sign(Kind::Org, first.body, id("alice"), &root_key()).unwrap();
    let silent = draft_of(&newest, |body| {
        *app_unit(body) = app_unit(body).clone().with_talk_custody(None)
    });
    assert_eq!(
        approval_custody_needed(&newest.body, &silent, &OrgPast::of([])),
        Ok(Custody::Hardware)
    );
}

#[test]
fn an_approval_that_ends_before_it_is_made_is_refused_even_within_the_skew() {
    let newest = newest();
    let draft = draft_of(&newest, |_| {});
    let (key, phone) = phone();
    let mut backwards = approval(&newest, &draft, &phone);
    backwards.at = Timestamp::parse("2026-12-16T12:01:50Z").unwrap();
    backwards.ends = Timestamp::parse("2026-12-16T12:01:30Z").unwrap();
    assert!(
        check(&newest, &draft, backwards, &key).is_err(),
        "it ends after now and is made within the skew, but ends before it is made"
    );
}

fn with_budget(body: &mut OrgDefinition, budget: Option<u32>) {
    *app_unit(body) = app_unit(body).clone().with_weekly_budget_usd(budget);
}

/// The custody needed to change the unit `app`'s own weekly budget from `before` to `after`.
fn budget_needed(before: Option<u32>, after: Option<u32>) -> Result<Custody, NeverApproved> {
    let mut newest = newest().body;
    with_budget(&mut newest, before);
    let mut draft = newest.clone();
    with_budget(&mut draft, after);
    approval_custody_needed(&newest, &draft, &OrgPast::of([]))
}

#[test]
fn a_browser_only_lowers_a_weekly_budget() {
    assert_eq!(budget_needed(Some(500), Some(400)), Ok(Custody::Browser));
    assert_eq!(budget_needed(Some(500), Some(500)), Ok(Custody::Browser));
    assert_eq!(
        budget_needed(Some(500), Some(501)),
        Ok(Custody::Hardware),
        "a raise"
    );
    assert_eq!(
        budget_needed(None, Some(500)),
        Ok(Custody::Hardware),
        "a budget given where the unit had none"
    );
    assert_eq!(
        budget_needed(Some(500), None),
        Ok(Custody::Hardware),
        "a budget taken away, which is no limit"
    );
}

/// acme with the KPI activation and a plan for `app`, which aims `aims` at it.
fn with_aims(aims: Vec<crate::outcome::Aim>) -> OrgDefinition {
    use crate::org::{Allocation, TeamPlan};
    use crate::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
    let mut body = newest().body;
    body.kpis = vec![Kpi {
        id: id("activation"),
        label: "Activation".into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }];
    let allocation = Allocation {
        new_feature: 100,
        improvement: 0,
        maintenance: 0,
        debt: 0,
        incident: 0,
    };
    let plan = TeamPlan::new(allocation, 200).with_aims(aims);
    *app_unit(&mut body) = app_unit(&mut body).clone().with_plan(Some(plan));
    body
}

#[test]
fn a_teams_aims_are_in_the_browser_row() {
    let aim = |epic: &str| crate::outcome::Aim {
        epic: epic.into(),
        kpi: id("activation"),
    };
    let newest = with_aims(vec![aim("E-1")]);
    for (what, aims) in [
        ("an aim set", vec![aim("E-1"), aim("E-2")]),
        ("an aim changed", vec![aim("E-2")]),
        ("an aim taken out", vec![]),
    ] {
        assert_eq!(
            approval_custody_needed(&newest, &with_aims(aims), &OrgPast::of([])),
            Ok(Custody::Browser),
            "{what}"
        );
    }
}
