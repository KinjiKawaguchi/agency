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
        one.load_org(&org).unwrap(),
        Some(ops.clone()),
        "the current version is the first"
    );
    assert_eq!(
        one.load_org_version(&org, 2).unwrap(),
        Some(ops.clone()),
        "and so is the history"
    );

    other.save_org(&ops).unwrap();
    assert_eq!(
        one.load_org(&org).unwrap(),
        Some(ops),
        "the same version again is taken as it is"
    );
}

#[test]
fn the_lock_of_an_orgs_versions_waits_for_the_one_who_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    let held = DataDir::new(path.clone())
        .lock_versions(&id("acme"), true)
        .unwrap()
        .expect("the first writer takes it");
    assert!(
        DataDir::new(path.clone())
            .lock_versions(&id("acme"), false)
            .unwrap()
            .is_none(),
        "a writer that does not wait is told at once that it is held"
    );
    let (sender, waited) = std::sync::mpsc::channel();
    let other = std::thread::spawn(move || {
        let _second = DataDir::new(path).lock_versions(&id("acme"), true).unwrap();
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

#[test]
fn two_threads_of_one_process_never_both_keep_a_version_of_one_number() {
    for round in 0..300 {
        let dir = tempfile::tempdir().unwrap();
        let data = std::sync::Arc::new(DataDir::new(dir.path().to_path_buf()));
        let v1 = first();
        data.save_org(&v1).unwrap();
        let docs = [with_department(&v1, "ops"), with_department(&v1, "sales")];
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let writers: Vec<_> = docs
            .iter()
            .cloned()
            .map(|doc| {
                let (data, barrier) = (data.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    let saved = data.save_org(&doc);
                    (doc, saved)
                })
            })
            .collect();
        let results: Vec<_> = writers.into_iter().map(|one| one.join().unwrap()).collect();
        let kept = data
            .load_org_version(&id("acme"), 2)
            .unwrap()
            .expect("one version 2 is kept");
        let taken: Vec<&SignedOrg> = results
            .iter()
            .filter(|(_, saved)| saved.is_ok())
            .map(|(doc, _)| doc)
            .collect();
        assert_eq!(
            taken,
            [&kept],
            "round {round}: exactly one is taken, and it is the kept one"
        );
        let refused = results.iter().find_map(|(_, saved)| saved.as_ref().err());
        assert_eq!(
            refused.map(|error| error.kind),
            Some(ErrorKind::Conflict),
            "round {round}: and the other is told so"
        );
    }
}

#[test]
fn a_temp_file_left_by_a_write_that_stopped_is_replaced_and_the_version_kept_is_this_one() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().to_path_buf());
    let v1 = first();
    data.save_org(&v1).unwrap();
    let ops = with_department(&v1, "ops");
    let history = dir
        .path()
        .join("orgs")
        .join("acme.history")
        .join(format!("{:06}.json", 2));
    let left = agency_adapters::files::temp_path(&history);
    std::fs::write(&left, "half a version").unwrap();
    data.save_org(&ops).unwrap();
    assert_eq!(data.load_org_version(&id("acme"), 2).unwrap(), Some(ops));
    assert!(!left.exists(), "nothing is left behind");
}

#[test]
fn a_version_not_kept_is_none_and_one_that_cannot_be_read_is_an_error_naming_the_file_only() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().to_path_buf());
    let v1 = first();
    data.save_org(&v1).unwrap();
    assert_eq!(data.load_org_version(&id("acme"), 1).unwrap(), Some(v1));
    assert_eq!(data.load_org_version(&id("acme"), 2).unwrap(), None);
    let path = dir
        .path()
        .join("orgs")
        .join("acme.history")
        .join(format!("{:06}.json", 1));
    std::fs::write(&path, "{ not a version").unwrap();

    let error = data.load_org_version(&id("acme"), 1).unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(!error.message.contains("not a version"), "{error:?}");
    assert!(
        !error.message.contains(dir.path().to_str().unwrap()),
        "{error:?}"
    );
}
