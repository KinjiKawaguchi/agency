//! A version of an org is kept once (agency#794). Two writers that read the same version, in two processes that
//! do not share a lock (an older binary, a script), each make a version N+1; the store keeps the first and refuses
//! the second, so no change is lost while its command says it was kept.
use agency_adapters::files::DataDir;
use agency_core::ports::OrgStore;
use agency_core::ErrorKind;
use agency_proto::keys::AccountKey;
use agency_proto::org::{Department, Person, Root, SignedOrg};
use agency_proto::signed::{Kind, Signed};
use agency_proto::{Id, OrgDefinition};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn key() -> AccountKey {
    AccountKey::from_seed([7; 32])
}

fn first() -> SignedOrg {
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key().public()),
        "2026-11-29T00:00:00Z".into(),
    )
    .with_people(vec![Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        key().public(),
    )]);
    Signed::sign(Kind::Org, body, id("alice"), &key()).unwrap()
}

/// The version after `before` with one department more: what a `dept-add` writes.
fn with_department(before: &SignedOrg, department: &str) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(before, "2026-11-29T00:01:00Z".into());
    let mut departments: Vec<Department> = body.groups().collect();
    departments.push(Department {
        id: id(department),
        label: department.to_uppercase(),
        parent: None,
        head: None,
    });
    body = body.with_departments(departments);
    Signed::sign(Kind::Org, body, id("alice"), &key()).unwrap()
}

#[test]
fn a_second_version_of_one_number_is_refused_and_the_first_kept() {
    let dir = tempfile::tempdir().unwrap();
    // Two handles on one directory, as two processes have, and no lock taken by either.
    let (one, other) = (
        DataDir::new(dir.path().to_path_buf()),
        DataDir::new(dir.path().to_path_buf()),
    );
    let v1 = first();
    one.save_org(&v1).unwrap();
    let (ops, sales) = (with_department(&v1, "ops"), with_department(&v1, "sales"));
    one.save_org(&ops).unwrap();

    let refused = other.save_org(&sales).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("run it again"),
        "{}",
        refused.message
    );
    let org = id("acme");
    assert_eq!(
        one.load_org(&org),
        Some(ops.clone()),
        "the current version is the first"
    );
    assert_eq!(
        one.load_org_version(&org, 2),
        Some(ops.clone()),
        "and so is the history"
    );

    other.save_org(&ops).unwrap();
    assert_eq!(
        one.load_org(&org),
        Some(ops),
        "the same version again is taken as it is"
    );
}

#[test]
fn the_lock_of_an_orgs_versions_waits_for_the_one_who_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    let held = DataDir::new(path.clone())
        .lock_versions(&id("acme"))
        .unwrap();
    let (sender, waited) = std::sync::mpsc::channel();
    let other = std::thread::spawn(move || {
        let _second = DataDir::new(path).lock_versions(&id("acme")).unwrap();
        sender.send(()).unwrap();
    });
    let early = waited.recv_timeout(std::time::Duration::from_millis(300));
    assert!(
        early.is_err(),
        "the second writer waits while the first holds the lock"
    );
    drop(held);
    waited
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("and goes on once it is let go");
    other.join().unwrap();
}
