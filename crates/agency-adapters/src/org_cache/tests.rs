use super::*;
use crate::files::{write_json, DataDir};
use agency_core::ports::OrgStore;
use agency_core::ErrorKind;
use agency_proto::org::{OrgDefinition, Root};
use agency_proto::{AccountKey, Kind, Signed};

fn acme() -> Id {
    Id::parse("acme").unwrap()
}

fn sign(body: OrgDefinition) -> SignedOrg {
    let key = AccountKey::from_seed([7; 32]);
    Signed::sign(Kind::Org, body, Id::parse("alice").unwrap(), &key).unwrap()
}

/// Version 1 of acme labelled `label`, and the version after it labelled `next`: two definitions of the same size.
fn versions(label: &str, next: &str) -> (SignedOrg, SignedOrg) {
    let key = AccountKey::from_seed([7; 32]);
    let root = Root::new(Id::parse("alice").unwrap(), key.public());
    let first = sign(OrgDefinition::new(
        acme(),
        label.into(),
        root,
        "2026-11-30T00:00:00Z".into(),
    ));
    let mut body = OrgDefinition::successor_of(&first, first.body.at.clone());
    body.label = next.into();
    (first, sign(body))
}

/// The store's own write of a definition, which these tests are about. A node keeps a definition through
/// `push_devices::keep_org`, which calls this and also drops the push registrations of removed devices.
fn save(data: &DataDir, doc: &SignedOrg) -> agency_core::Result<()> {
    OrgStore::save_org(data, doc)
}

/// When the files of the tests below were written, as their injected key says.
fn written_at() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// One key for every file: a new file that got the old one's inode, size and time.
fn one_key(_path: &Path) -> Option<FileKey> {
    Some(FileKey {
        device: 1,
        id: 7,
        len: 100,
        modified: Some(written_at()),
    })
}

fn a_moment_later() -> SystemTime {
    written_at() + Duration::from_millis(500)
}

fn long_after() -> SystemTime {
    written_at() + Duration::from_secs(10)
}

#[test]
fn a_new_file_with_the_old_ones_key_is_read_while_the_file_is_recent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    let cache = OrgCache::with(one_key, a_moment_later);
    let (one, two) = versions("Acme one", "Acme two");
    write_json(&path, &one).unwrap();
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme one"
    );
    write_json(&path, &two).unwrap();
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme two",
        "the same key, but the file was too recent to keep a copy of"
    );
}

#[test]
fn a_settled_file_is_parsed_once_and_a_recent_one_each_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    write_json(&path, &versions("Acme", "Acme two").0).unwrap();
    let settled = OrgCache::with(one_key, long_after);
    let first = settled.load(&acme(), &path).unwrap().unwrap();
    assert!(Arc::ptr_eq(
        &first,
        &settled.load(&acme(), &path).unwrap().unwrap()
    ));
    let recent = OrgCache::with(one_key, a_moment_later);
    let first = recent.load(&acme(), &path).unwrap().unwrap();
    assert!(!Arc::ptr_eq(
        &first,
        &recent.load(&acme(), &path).unwrap().unwrap()
    ));
}

#[test]
fn a_write_of_this_process_drops_the_kept_copy_whatever_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::with_org_cache(dir.path().into(), OrgCache::with(one_key, long_after));
    let (one, two) = versions("Acme one", "Acme two");
    save(&data, &one).unwrap();
    assert_eq!(
        data.load_org(&acme()).unwrap().unwrap().body.label,
        "Acme one"
    );
    save(&data, &two).unwrap();
    assert_eq!(
        data.load_org(&acme()).unwrap().unwrap().body.label,
        "Acme two",
        "the key did not change, the write went through the cache"
    );
}

#[test]
fn a_version_is_not_written_over_the_one_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().into());
    let (one, two) = versions("Acme one", "Acme two");
    save(&data, &one).unwrap();
    save(&data, &two).unwrap();
    let refused = save(&data, &one).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert_eq!(
        data.load_org(&acme()).unwrap().unwrap().body.label,
        "Acme two"
    );
}

#[test]
fn on_disk_a_settled_file_is_kept_and_a_file_put_in_its_place_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    let cache = OrgCache::default();
    let (one, two) = versions("Acme one", "Acme two");
    let settle = |path: &Path| {
        let old = SystemTime::now() - Duration::from_secs(10);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(old)
            .unwrap();
    };
    write_json(&path, &one).unwrap();
    settle(&path);
    let first = cache.load(&acme(), &path).unwrap().unwrap();
    assert!(Arc::ptr_eq(
        &first,
        &cache.load(&acme(), &path).unwrap().unwrap()
    ));
    write_json(&path, &two).unwrap();
    settle(&path);
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme two"
    );
}

#[test]
fn a_file_that_is_gone_is_no_definition_and_one_that_cannot_be_read_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    let cache = OrgCache::default();
    write_json(&path, &versions("Acme", "Acme two").0).unwrap();
    assert!(cache.load(&acme(), &path).unwrap().is_some());
    std::fs::remove_file(&path).unwrap();
    assert!(cache.load(&acme(), &path).unwrap().is_none());
    std::fs::write(&path, "not a definition").unwrap();
    let error = cache.load(&acme(), &path).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Internal);
    assert!(
        error
            .message
            .starts_with("orgs/acme.json of this node could not be read"),
        "{}",
        error.message
    );
    assert!(
        !error.message.contains("not a definition"),
        "nothing it holds: {}",
        error.message
    );
}

/// On a file system that gives a freed inode to the next file (ext4: a, b, a, b), a definition written twice after a
/// read, of the same size and within one step of the clock, has the key of the one read (AgencyCore2's case).
#[test]
fn a_definition_written_twice_after_it_was_read_is_never_the_one_that_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    let cache = OrgCache::default();
    let (one, two) = versions("Acme 1", "Acme 2");
    let (_, three) = versions("Acme 2", "Acme 3");
    write_json(&path, &one).unwrap();
    let first_time = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme 1"
    );
    write_json(&path, &two).unwrap();
    write_json(&path, &three).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(first_time)
        .unwrap();
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme 3"
    );
}

thread_local! {
    /// What `read_then_write` does right after it read a file.
    static AFTER_READ: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Reads the file, then runs the step a test set, as a write of this process landing just after the read would.
fn read_then_write(path: &Path) -> agency_core::Result<Option<SignedOrg>> {
    let doc = super::read_org(path);
    if let Some(step) = AFTER_READ.with(|step| step.borrow_mut().take()) {
        step();
    }
    doc
}

#[test]
fn a_write_between_the_read_and_the_keeping_leaves_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("acme.json");
    let cache = Arc::new(OrgCache::with(one_key, long_after).reading_with(read_then_write));
    let (one, two) = versions("Acme one", "Acme two");
    write_json(&path, &one).unwrap();
    let (writer, written) = (cache.clone(), path.clone());
    AFTER_READ.with(|step| {
        *step.borrow_mut() = Some(Box::new(move || {
            writer.write(&acme(), || write_json(&written, &two).unwrap());
        }))
    });
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme one",
        "what was read before the write"
    );
    assert_eq!(
        cache.load(&acme(), &path).unwrap().unwrap().body.label,
        "Acme two",
        "the key did not change, and the copy read before the write was not kept"
    );
}
