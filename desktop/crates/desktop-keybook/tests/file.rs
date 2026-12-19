//! The key book on disk (P15 of #2138): only a missing file is the empty book, a file the app could not have written is never
//! read as a book (and never as an empty one), a write replaces the book only when it is still the one that was read, and two
//! processes that write at once are one winner and one `Changed`; a process that dies holding the lock leaves none.
use agency_proto::{Id, PublicKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_decide::{BookFailure, BookStore, KeyBook, KeyRecord, KeyScope};
use desktop_keybook::FileKeyBook;
use p256::ecdsa::SigningKey;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn key(byte: u8) -> PublicKey {
    let point = SigningKey::from_slice(&[byte; 32])
        .unwrap()
        .verifying_key()
        .to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

fn scope(account: &str) -> KeyScope {
    KeyScope::new("https://node.example", Id::parse(account).unwrap())
}

/// A book of one pair with its first key.
fn book_of(account: &str, byte: u8) -> KeyBook {
    let scope = scope(account);
    KeyBook::default()
        .with_new(
            scope.clone(),
            KeyRecord::loaded(scope.reference(), key(byte), true),
        )
        .unwrap()
}

/// A folder of its own for one test, removed after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("desktop-keybook-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn building_the_book_opens_and_writes_nothing_and_the_first_read_makes_its_folder() {
    let folder = Folder::new("built");
    let mut book = FileKeyBook::at(folder.path("keys"));
    assert!(
        !folder.0.exists(),
        "a book that is only built leaves nothing on the disk"
    );
    assert_eq!(book.load(), Ok(KeyBook::default()));
    assert!(
        folder.path("keys").is_dir(),
        "the first read makes the folder"
    );
    assert!(!folder.path("keys").join("keys.json").exists());
}

#[test]
fn a_missing_file_is_the_empty_book_and_only_a_missing_file_is() {
    let folder = Folder::new("missing");
    let mut book = FileKeyBook::at(&folder.0);
    assert_eq!(book.load(), Ok(KeyBook::default()));
    assert!(!folder.path("keys.json").exists(), "reading writes nothing");
}

#[test]
fn a_book_written_is_the_book_read_and_a_second_write_replaces_it() {
    let folder = Folder::new("round");
    let mut book = FileKeyBook::at(&folder.0);
    let first = book_of("alice", 1);
    book.swap(&KeyBook::default(), &first).unwrap();
    assert_eq!(book.load(), Ok(first.clone()));
    // A new handle of the same folder reads the same: nothing is kept in memory.
    assert_eq!(FileKeyBook::at(&folder.0).load(), Ok(first.clone()));
    let second = first
        .without(&scope("alice"))
        .with_new(
            scope("bob"),
            KeyRecord::loaded(scope("bob").reference(), key(2), true),
        )
        .unwrap();
    book.swap(&first, &second).unwrap();
    assert_eq!(book.load(), Ok(second));
    assert!(
        !folder.path("keys.json.tmp").exists(),
        "the temporary name is gone"
    );
}

#[test]
fn a_write_from_a_book_that_is_not_the_one_on_disk_is_changed_and_writes_nothing() {
    let folder = Folder::new("changed");
    let mut book = FileKeyBook::at(&folder.0);
    let ours = book_of("alice", 1);
    book.swap(&KeyBook::default(), &ours).unwrap();
    let before = fs::read(folder.path("keys.json")).unwrap();
    // Someone else wrote first: what this writer read is no longer the book.
    let stale = KeyBook::default();
    assert_eq!(
        book.swap(&stale, &book_of("bob", 2)),
        Err(BookFailure::Changed)
    );
    assert_eq!(fs::read(folder.path("keys.json")).unwrap(), before);
    assert_eq!(book.load(), Ok(ours));
}

#[test]
fn a_file_that_is_not_a_book_the_app_wrote_is_failed_and_never_empty() {
    let folder = Folder::new("junk");
    let mut book = FileKeyBook::at(&folder.0);
    book.swap(&KeyBook::default(), &book_of("alice", 1))
        .unwrap();
    let good = fs::read_to_string(folder.path("keys.json")).unwrap();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("junk", b"not json at all".to_vec()),
        ("empty file", Vec::new()),
        (
            "another version",
            good.replace("\"version\": 1", "\"version\": 2")
                .into_bytes(),
        ),
        (
            "an unknown field",
            good.replace("\"version\": 1", "\"version\": 1, \"extra\": true")
                .into_bytes(),
        ),
        (
            "an unknown field in a key",
            good.replace("\"generation\": 0", "\"generation\": 0, \"secret\": \"x\"")
                .into_bytes(),
        ),
        (
            "too large, though a book",
            [good.as_bytes(), &vec![b' '; 600 * 1024]].concat(),
        ),
    ];
    for (name, bytes) in cases {
        fs::write(folder.path("keys.json"), bytes).unwrap();
        assert_eq!(book.load(), Err(BookFailure::Failed), "{name}");
        assert_eq!(
            book.swap(&KeyBook::default(), &book_of("bob", 2)),
            Err(BookFailure::Failed),
            "{name}: a write over it"
        );
    }
}

#[test]
fn a_file_that_points_a_pair_at_another_pairs_key_is_failed() {
    let folder = Folder::new("tamper");
    let mut book = FileKeyBook::at(&folder.0);
    let both = book_of("alice", 1)
        .with_new(
            scope("bob"),
            KeyRecord::loaded(scope("bob").reference(), key(2), true),
        )
        .unwrap();
    book.swap(&KeyBook::default(), &both).unwrap();
    let text = fs::read_to_string(folder.path("keys.json")).unwrap();
    let (alice, bob) = (scope("alice").reference(), scope("bob").reference());
    assert!(text.contains(&alice) && text.contains(&bob));
    let swapped = text
        .replace(&alice, "@@")
        .replace(&bob, &alice)
        .replace("@@", &bob);
    fs::write(folder.path("keys.json"), swapped).unwrap();
    assert_eq!(book.load(), Err(BookFailure::Failed));
}

#[test]
fn a_leftover_temporary_file_is_removed_and_the_book_is_whole() {
    let folder = Folder::new("leftover");
    let mut book = FileKeyBook::at(&folder.0);
    fs::create_dir_all(&folder.0).unwrap();
    fs::write(
        folder.path("keys.json.tmp"),
        b"{ a write that stopped half way",
    )
    .unwrap();
    let first = book_of("alice", 1);
    book.swap(&KeyBook::default(), &first).unwrap();
    assert_eq!(book.load(), Ok(first));
    assert!(!folder.path("keys.json.tmp").exists());
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_opened_is_failed_and_not_the_empty_book() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("unreadable");
    let mut book = FileKeyBook::at(&folder.0);
    book.swap(&KeyBook::default(), &book_of("alice", 1))
        .unwrap();
    fs::set_permissions(folder.path("keys.json"), fs::Permissions::from_mode(0o000)).unwrap();
    // A process that may read it anyway (the superuser) has nothing to show here.
    if fs::File::open(folder.path("keys.json")).is_err() {
        assert_eq!(book.load(), Err(BookFailure::Failed));
    }
    fs::set_permissions(folder.path("keys.json"), fs::Permissions::from_mode(0o600)).unwrap();
}

#[cfg(unix)]
#[test]
fn the_folder_and_the_files_are_for_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("modes");
    let mut book = FileKeyBook::at(&folder.0);
    book.swap(&KeyBook::default(), &book_of("alice", 1))
        .unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&folder.0), 0o700);
    assert_eq!(mode(&folder.path("keys.json")), 0o600);
    assert_eq!(mode(&folder.path("keys.lock")), 0o600);
}

// The two-process tests run this very test binary again as a child, told what to do by the environment: the child's entry is
// the test `child`, which does nothing in a normal run.

const ROLE: &str = "DESKTOP_KEYBOOK_ROLE";
const DIRECTORY: &str = "DESKTOP_KEYBOOK_DIR";
const WHO: &str = "DESKTOP_KEYBOOK_WHO";

fn spawn(role: &str, directory: &Path, who: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--nocapture", "--test-threads=1"])
        .env(ROLE, role)
        .env(DIRECTORY, directory)
        .env(WHO, who)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn wait_for(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What a child process does. In a normal run no role is set and this is nothing.
#[test]
fn child() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    let directory = PathBuf::from(std::env::var(DIRECTORY).unwrap());
    let who = std::env::var(WHO).unwrap();
    match role.as_str() {
        // Reads the book, says so, waits until the other has read too, then writes its own book from what it read.
        "swapper" => {
            let mut book = FileKeyBook::at(&directory);
            let read = book.load().unwrap();
            fs::write(directory.join(format!("read-{who}")), b"").unwrap();
            wait_for(&directory.join("read-a"));
            wait_for(&directory.join("read-b"));
            let mine = book_of(
                if who == "a" { "alice" } else { "bob" },
                if who == "a" { 1 } else { 2 },
            );
            let said = match book.swap(&read, &mine) {
                Ok(()) => "won",
                Err(BookFailure::Changed) => "changed",
                Err(BookFailure::Failed) => "failed",
            };
            fs::write(directory.join(format!("result-{who}")), said).unwrap();
        }
        // Takes the lock and holds it until it is killed.
        "holder" => {
            let lock = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(directory.join("keys.lock"))
                .unwrap();
            lock.lock().unwrap();
            fs::write(directory.join("holding"), b"").unwrap();
            std::thread::sleep(Duration::from_secs(600));
        }
        other => panic!("{other}"),
    }
}

#[test]
fn two_processes_that_write_from_the_same_read_are_one_winner_and_one_changed() {
    let folder = Folder::new("race");
    fs::create_dir_all(&folder.0).unwrap();
    let (mut a, mut b) = (
        spawn("swapper", &folder.0, "a"),
        spawn("swapper", &folder.0, "b"),
    );
    assert!(a.wait().unwrap().success() && b.wait().unwrap().success());
    let mut results: Vec<String> = ["a", "b"]
        .iter()
        .map(|who| fs::read_to_string(folder.path(&format!("result-{who}"))).unwrap())
        .collect();
    results.sort();
    assert_eq!(results, vec!["changed", "won"]);
    // The book on disk is the winner's, whole.
    let on_disk = FileKeyBook::at(&folder.0).load().unwrap();
    let alices = on_disk.find(&scope("alice")).is_some();
    let bobs = on_disk.find(&scope("bob")).is_some();
    assert!(alices ^ bobs, "one pair's book, not a mixture");
}

#[test]
fn a_process_killed_while_it_holds_the_lock_leaves_none() {
    let folder = Folder::new("killed");
    fs::create_dir_all(&folder.0).unwrap();
    let mut holder = spawn("holder", &folder.0, "x");
    wait_for(&folder.path("holding"));
    let directory = folder.0.clone();
    let writer = std::thread::spawn(move || {
        let mut book = FileKeyBook::at(&directory);
        book.swap(&KeyBook::default(), &book_of("alice", 1))
    });
    // The writer waits on the lock the child holds.
    std::thread::sleep(Duration::from_millis(500));
    assert!(!writer.is_finished(), "it waits while the lock is held");
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert_eq!(
        writer.join().unwrap(),
        Ok(()),
        "the system released the lock and the writer went on"
    );
    assert!(
        FileKeyBook::at(&folder.0)
            .load()
            .unwrap()
            .find(&scope("alice"))
            .is_some()
    );
}
