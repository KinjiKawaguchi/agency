//! The kept envelopes on disk: each is its own file that holds the signed envelope and nothing else, owner only, under
//! the folder of its node and account, and gone when it is forgotten.
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Id, Payload, Signed};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_decide::{KeptStore, NotWritten};
use desktop_keybook::FileKeptStore;
use p256::ecdsa::SigningKey;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn document(byte: u8, at: &str) -> Signed<Envelope> {
    let point = SigningKey::from_slice(&[7; 32])
        .unwrap()
        .verifying_key()
        .to_sec1_point(false);
    let public =
        agency_proto::PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes())))
            .unwrap();
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Answer,
        org: Id::parse("acme").unwrap(),
        team: Id::parse("app").unwrap(),
        target: "r-1".to_owned(),
        payload: Payload {
            text: "Go ahead.".to_owned(),
            choice: Some("ship".to_owned()),
            seen: None,
        },
        account: Id::parse("alice").unwrap(),
        at: at.to_owned(),
    };
    serde_json::from_value(serde_json::json!({
        "body": body,
        "signer": public.device_id(),
        "signature": STANDARD.encode([1; 64]),
    }))
    .unwrap()
}

/// A folder of its own for one test, removed after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("desktop-kept-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> FileKeptStore {
        FileKeptStore::of(&self.0, "https://node.example", "alice")
    }

    /// Every file below the folder, the lock aside.
    fn files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in fs::read_dir(&self.0).into_iter().flatten() {
            for file in fs::read_dir(folder.unwrap().path()).unwrap() {
                let path = file.unwrap().path();
                if path.file_name().unwrap() != "kept.lock" {
                    found.push(path);
                }
            }
        }
        found.sort();
        found
    }
}

/// Another writer, at work: the folder's lock, held while this lives.
fn writing(folder: &Path) -> fs::File {
    let lock = fs::File::options()
        .write(true)
        .open(folder.join("kept.lock"))
        .unwrap();
    lock.lock().unwrap();
    lock
}

#[test]
fn a_file_another_writer_has_not_finished_is_not_taken_for_a_leftover() {
    let folder = Folder::new("writing");
    let store = folder.store();
    store.keep(&document(1, LATER)).unwrap();
    let dir = folder.files().remove(0).parent().unwrap().to_owned();
    let half = dir.join(format!("{}.tmp", "05".repeat(16)));
    fs::write(&half, b"{").unwrap();
    let held = writing(&dir);
    assert_eq!(store.load().len(), 1, "a read does not wait for the writer");
    assert!(half.exists(), "the writer's file is left to it");
    drop(held);
    assert_eq!(store.load().len(), 1);
    assert!(!half.exists());
}

#[test]
fn a_write_gives_up_on_a_writer_that_keeps_the_lock() {
    let folder = Folder::new("stuck");
    let store = folder.store();
    store.keep(&document(1, LATER)).unwrap();
    let dir = folder.files().remove(0).parent().unwrap().to_owned();
    let held = writing(&dir);
    let other = store.clone();
    let (done, answered) = mpsc::channel();
    thread::spawn(move || done.send(other.keep(&document(2, LATER))));
    assert_eq!(
        answered.recv_timeout(Duration::from_secs(30)),
        Ok(Err(NotWritten))
    );
    assert_eq!(folder.files().len(), 1);
    drop(held);
}

#[test]
fn a_write_waits_for_the_writer_before_it() {
    let folder = Folder::new("turns");
    let store = folder.store();
    store.keep(&document(1, LATER)).unwrap();
    let dir = folder.files().remove(0).parent().unwrap().to_owned();
    let held = writing(&dir);
    let other = store.clone();
    let keep = thread::spawn(move || other.keep(&document(2, LATER)));
    thread::sleep(Duration::from_millis(300));
    assert_eq!(folder.files().len(), 1, "nothing is written meanwhile");
    drop(held);
    keep.join().unwrap().unwrap();
    assert_eq!(folder.files().len(), 2);
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EARLIER: &str = "2026-11-23T12:00:00Z";
const LATER: &str = "2026-11-24T12:00:00Z";

#[test]
fn what_is_kept_is_read_back_by_another_store_oldest_first_and_goes_when_forgotten() {
    let folder = Folder::new("round");
    let store = folder.store();
    assert!(store.load().is_empty());
    assert!(
        !folder.0.exists(),
        "nothing is written before an envelope is kept"
    );
    let (later, earlier) = (document(1, LATER), document(2, EARLIER));
    store.keep(&later).unwrap();
    store.keep(&earlier).unwrap();
    store.keep(&later).unwrap();
    assert_eq!(folder.store().load(), [earlier.clone(), later.clone()]);
    store.forget(&later.body.id).unwrap();
    store.forget(&later.body.id).unwrap();
    assert_eq!(folder.store().load(), std::slice::from_ref(&earlier));
    store.forget(&earlier.body.id).unwrap();
    assert!(folder.files().is_empty());
}

#[test]
fn the_file_holds_the_signed_envelope_and_nothing_else() {
    let folder = Folder::new("content");
    let document = document(1, LATER);
    folder.store().keep(&document).unwrap();
    let files = folder.files();
    assert_eq!(files.len(), 1);
    assert_eq!(
        fs::read(&files[0]).unwrap(),
        serde_json::to_vec(&document).unwrap()
    );
}

#[cfg(unix)]
#[test]
fn the_file_and_its_folder_are_the_owners_alone() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("modes");
    folder.store().keep(&document(1, LATER)).unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let file = folder.files().remove(0);
    assert_eq!(mode(&file), 0o600);
    assert_eq!(mode(file.parent().unwrap()), 0o700);
}

#[test]
fn another_account_or_node_does_not_read_them() {
    let folder = Folder::new("scopes");
    folder.store().keep(&document(1, LATER)).unwrap();
    for (origin, account) in [
        ("https://node.example", "bob"),
        ("https://other.example", "alice"),
        ("https://node.examplea", "lice"),
    ] {
        assert!(
            FileKeptStore::of(&folder.0, origin, account)
                .load()
                .is_empty()
        );
    }
}

#[test]
fn a_file_that_is_not_the_envelope_it_is_named_by_is_left_alone_and_a_half_written_one_is_removed()
{
    let folder = Folder::new("unread");
    let store = folder.store();
    store.keep(&document(1, LATER)).unwrap();
    let dir = folder.files().remove(0).parent().unwrap().to_owned();
    let text = serde_json::to_vec(&document(2, LATER)).unwrap();
    let misnamed = dir.join(format!("{}.json", "03".repeat(16)));
    fs::write(&misnamed, &text).unwrap();
    let broken = dir.join(format!("{}.json", "04".repeat(16)));
    fs::write(&broken, b"{").unwrap();
    let mut too_large = text.clone();
    too_large.resize(512 * 1024 + 1, b' ');
    let large = dir.join(format!("{}.json", "02".repeat(16)));
    fs::write(&large, too_large).unwrap();
    let other = dir.join(format!("{}.old", "02".repeat(16)));
    fs::write(&other, &text).unwrap();
    let half = dir.join(format!("{}.tmp", "05".repeat(16)));
    fs::write(&half, &text).unwrap();
    assert_eq!(store.load(), [document(1, LATER)]);
    assert!(misnamed.exists() && broken.exists() && large.exists());
    assert!(!half.exists() && other.exists());
}
