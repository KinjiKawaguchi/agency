//! The libraries of requests' pages, as the owner's home node serves them (`GET /api/page-libs`, "Request pages" in
//! docs/protocol.md): a client asks for one by the exact address the page names, the node takes the address only when
//! it is on the list (`LibraryUrl`), fetches it from that CDN once, and serves the bytes it kept from then on, so that no
//! client reaches a library's CDN.
//!
//! - **The first answer is pinned.** The node keeps the SHA-256 of the bytes it first served for an address
//!   (`page-libs/pins.json`, with how many addresses each member's reads pinned), and never serves other bytes for it: a later fetch that answers otherwise (after the file
//!   was let go, below) is refused and said in the log. A version is exact, so its bytes never change.
//! - **Kept within a bound.** The files are kept as `page-libs/<sha256>`, at most `LIBRARY_CACHE_BYTES` together; the
//!   least recently served go first. A file read back is checked against its pin.
//! - **Each member pins within a share of its own.** The owner's reads pin at most `MOST_PINS` new addresses, apart
//!   from the guests'; each guest's at most `MOST_GUEST_PINS`, and the guests' together at most `MOST_GUESTS_PINS`. A
//!   pin is never let go, and is counted against the member whose read made it alone, so that what guests' pages name
//!   never takes the room the owner's pages need, nor a guest's that of another guest below the guests' total. An address
//!   already pinned is served to every member and counted again against no one.
//! - **One fetch of an address at a time**, and at most `LIBRARY_READS_PER_MINUTE` reads a minute of one member.
//! - **The fetch** is the built-in plugins' connection (`built_in_http`): https with the certificate checked, no
//!   redirect, no proxy, no compression, a name connected to only at public addresses, a body of at most
//!   `LIBRARY_FILE_BYTES`, `LIBRARY_CONNECT_SECONDS` to connect and `LIBRARY_FETCH_SECONDS` in all. The address is built
//!   from the host and the segments the grammar read, never by joining texts.
use crate::built_in_http::{Https, Origin, Unread};
use crate::public_address::Lookup;
use agency_proto::client::GuestRef;
use agency_proto::page::{limits, LibraryHost, LibraryKind, LibraryUrl};
use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DIR: &str = "page-libs";
const PINS: &str = "pins.json";
/// The most addresses the owner's reads pin: one beyond is not fetched, so that the pins stay a bounded file.
pub const MOST_PINS: usize = 4_096;
/// The most addresses each guest's reads pin, a share of its own that no other member's pins take.
pub const MOST_GUEST_PINS: usize = MOST_PINS / 8;
/// The most addresses the guests' reads pin together, apart from the owner's `MOST_PINS`, so that the pins stay a bounded
/// file however many guests the node has.
pub const MOST_GUESTS_PINS: usize = MOST_PINS;
/// The members whose reads of the minute the store counts before it forgets those whose minute has passed.
const MOST_READERS: usize = 10_000;

/// What a library's CDN answered for an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    Bytes(Vec<u8>),
    /// The CDN has no such file (404).
    NotFound,
    /// The file passed `LIBRARY_FILE_BYTES`.
    TooLarge,
    /// No answer that can be served: a timeout, a refused address, another status.
    Unavailable,
}

/// Where the node fetches a library from.
#[async_trait]
pub trait LibrarySource: Send + Sync {
    async fn fetch(&self, url: &LibraryUrl) -> Fetched;
}

/// The three CDNs of the list, over the built-in plugins' connection.
pub struct Cdn {
    lookup: Lookup,
    origin_of: Box<dyn Fn(LibraryHost) -> Option<Origin> + Send + Sync>,
}

impl Cdn {
    pub fn new(lookup: Lookup) -> Self {
        Self {
            lookup,
            origin_of: Box::new(|host| Origin::https(host.name())),
        }
    }

    /// The CDNs stood in for by a test's host on `port`.
    #[cfg(any(test, feature = "test-origins"))]
    pub fn on_loopback_for_tests(lookup: Lookup, port: u16) -> Self {
        Self {
            lookup,
            origin_of: Box::new(move |_| Some(Origin::loopback_for_tests(port))),
        }
    }
}

#[async_trait]
impl LibrarySource for Cdn {
    async fn fetch(&self, url: &LibraryUrl) -> Fetched {
        let Some(origin) = (self.origin_of)(url.host()) else {
            return Fetched::Unavailable;
        };
        let connect = Duration::from_secs(limits::LIBRARY_CONNECT_SECONDS);
        let within = Duration::from_secs(limits::LIBRARY_FETCH_SECONDS);
        let Some(https) =
            Https::to_public_connecting_within(origin, &self.lookup, connect, within).await
        else {
            return Fetched::Unavailable;
        };
        let https = https.with_max_body(limits::LIBRARY_FILE_BYTES);
        match https.get(&url.path_segments(), &[], None, "*/*").await {
            Ok(reply) if reply.status == 200 => Fetched::Bytes(reply.body),
            Ok(reply) if reply.status == 404 => Fetched::NotFound,
            Ok(_) | Err(Unread::TimedOut | Unread::Failed) => Fetched::Unavailable,
            Err(Unread::TooLarge) => Fetched::TooLarge,
        }
    }
}

/// A library as the route serves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Served {
    pub bytes: Vec<u8>,
    pub kind: LibraryKind,
}

/// Why a library was not served, in the node's own words: never what the CDN said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotServed {
    /// The address is not on the list; the rule it broke.
    NotListed(String),
    /// The member passed `LIBRARY_READS_PER_MINUTE`.
    TooMany,
    /// No page the reader is given names the address.
    NotNamed,
    NotFound,
    TooLarge,
    /// The CDN answered other bytes than those the node pinned for the address.
    Changed,
    Unavailable,
}

impl NotServed {
    /// The sentence of the refusal, naming the bound it passed.
    pub fn sentence(&self) -> String {
        match self {
            Self::NotListed(why) => format!("the library is not on the list: {why}"),
            Self::NotNamed => "no page you are given names the library".into(),
            Self::TooMany => format!(
                "more than {} library reads in a minute",
                limits::LIBRARY_READS_PER_MINUTE
            ),
            Self::NotFound => "the CDN has no such file".into(),
            Self::TooLarge => format!(
                "the library is larger than {} bytes",
                limits::LIBRARY_FILE_BYTES
            ),
            Self::Changed => {
                "the library's bytes differ from those this node first served for its address"
                    .into()
            }
            Self::Unavailable => "the library is not available".into(),
        }
    }
}

/// What the store knows, read from `pins.json` and the files at the first use.
#[derive(Default)]
struct Kept {
    /// Each address served, and the SHA-256 (hex) of its bytes. Never let go.
    pins: BTreeMap<String, String>,
    /// How many of the pins each member's reads made, by the member's account.
    counts: BTreeMap<String, usize>,
    /// The digests whose file is kept, with its size and when it was last served (a count of reads).
    files: HashMap<String, (u64, u64)>,
    total: u64,
    tick: u64,
}

/// `pins.json`: the pins and each member's count of them. A file of the pins alone, as an earlier node wrote it, is read
/// as pins that count against no member.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum PinsFile {
    Counted {
        pins: BTreeMap<String, String>,
        counts: BTreeMap<String, usize>,
    },
    PinsAlone(BTreeMap<String, String>),
}

/// `pins.json` as the store writes it.
#[derive(serde::Serialize)]
struct PinsWritten<'a> {
    pins: &'a BTreeMap<String, String>,
    counts: &'a BTreeMap<String, usize>,
}

/// The reads of one member in the current minute.
struct Reads {
    since: Instant,
    count: u32,
}

/// What the store reads the time from, for the reads of a minute.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

pub struct Libraries {
    dir: PathBuf,
    source: Arc<dyn LibrarySource>,
    log: crate::Log,
    kept: Mutex<Option<Kept>>,
    reads: Mutex<HashMap<String, Reads>>,
    fetching: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    cache_bytes: u64,
    clock: Clock,
}

impl Libraries {
    pub fn new(root: &Path, source: Arc<dyn LibrarySource>, log: crate::Log) -> Self {
        Self::bounded(root, source, log, limits::LIBRARY_CACHE_BYTES)
    }

    /// The store with its files kept within `cache_bytes` (tests use a small bound).
    pub fn bounded(
        root: &Path,
        source: Arc<dyn LibrarySource>,
        log: crate::Log,
        cache_bytes: u64,
    ) -> Self {
        Self {
            dir: root.join(DIR),
            source,
            log,
            kept: Mutex::new(None),
            reads: Mutex::new(HashMap::new()),
            fetching: Mutex::new(HashMap::new()),
            cache_bytes,
            clock: Arc::new(Instant::now),
        }
    }

    /// The same store, reading the time from `clock`.
    #[must_use]
    pub fn with_clock(self, clock: Clock) -> Self {
        Self { clock, ..self }
    }

    /// The library at `address` for the member `account`, whose pages are not asked about: the node's owner's. Its reads
    /// pin at most `MOST_PINS` new addresses.
    pub async fn serve(&self, account: &str, address: &str) -> Result<Served, NotServed> {
        self.serve_within(account, address, |_| async { true }, Share::Owner)
            .await
    }

    /// The library at `address` for `guest`, when `is_named` says a page the guest is given names it. The guest's reads and
    /// pins are counted by its org and member together (`guest_key`), so that guests of two orgs on one node never share
    /// one count. It is
    /// asked once the address is on the list and the guest is within its reads, and a library no page names is neither
    /// fetched nor kept. The guest's reads pin at most `MOST_GUEST_PINS` new addresses, counted against it alone, while the
    /// guests' together are below `MOST_GUESTS_PINS`, so that what it reads never takes the room the owner's pages need,
    /// nor another guest's below the guests' total.
    pub async fn serve_named<F, Fut>(
        &self,
        guest: &GuestRef,
        address: &str,
        is_named: F,
    ) -> Result<Served, NotServed>
    where
        F: FnOnce(LibraryUrl) -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        self.serve_within(&guest_key(guest), address, is_named, Share::Guest)
            .await
    }

    /// The library at `address` for `account`, when `is_named` says so, pinning a new address only while `share` has
    /// room for one of `account`'s.
    async fn serve_within<F, Fut>(
        &self,
        account: &str,
        address: &str,
        is_named: F,
        share: Share,
    ) -> Result<Served, NotServed>
    where
        F: FnOnce(LibraryUrl) -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        self.count_read(account)?;
        let url = LibraryUrl::parse(address).map_err(NotServed::NotListed)?;
        if !is_named(url.clone()).await {
            return Err(NotServed::NotNamed);
        }
        if let Some(bytes) = self.kept_bytes(&url) {
            return Ok(served(bytes, &url));
        }
        let gate = self.gate_of(url.as_str());
        let held = gate.lock().await;
        let result = match self.kept_bytes(&url) {
            Some(bytes) => Ok(served(bytes, &url)),
            None if !self.may_pin(&url, account, share) => Err(NotServed::Unavailable),
            None => self.fetch_and_keep(&url, account, share).await,
        };
        drop(held);
        self.release_gate(url.as_str(), &gate);
        result
    }

    fn count_read(&self, account: &str) -> Result<(), NotServed> {
        let now = (self.clock)();
        let mut reads = lock(&self.reads);
        if reads.len() > MOST_READERS {
            reads.retain(|_, one| now.duration_since(one.since) < Duration::from_secs(60));
        }
        let one = reads.entry(account.to_owned()).or_insert(Reads {
            since: now,
            count: 0,
        });
        if now.duration_since(one.since) >= Duration::from_secs(60) {
            *one = Reads {
                since: now,
                count: 0,
            };
        }
        if one.count >= limits::LIBRARY_READS_PER_MINUTE {
            return Err(NotServed::TooMany);
        }
        one.count += 1;
        Ok(())
    }

    fn gate_of(&self, address: &str) -> Arc<tokio::sync::Mutex<()>> {
        lock(&self.fetching)
            .entry(address.to_owned())
            .or_default()
            .clone()
    }

    /// Lets the gate of an address go once no read waits on it, so that the map holds only addresses being fetched.
    fn release_gate(&self, address: &str, gate: &Arc<tokio::sync::Mutex<()>>) {
        let mut fetching = lock(&self.fetching);
        if Arc::strong_count(gate) <= 2 {
            fetching.remove(address);
        }
    }

    /// The kept bytes of an address, when its file is there and holds the pinned bytes.
    fn kept_bytes(&self, url: &LibraryUrl) -> Option<Vec<u8>> {
        let mut guard = lock(&self.kept);
        let kept = guard.get_or_insert_with(|| self.read_kept());
        let digest = kept.pins.get(url.as_str())?.clone();
        kept.files.get(&digest)?;
        let bytes = fs::read(self.dir.join(&digest)).ok();
        match bytes.filter(|bytes| hex_digest(bytes) == digest) {
            Some(bytes) => {
                kept.tick += 1;
                let tick = kept.tick;
                if let Some(file) = kept.files.get_mut(&digest) {
                    file.1 = tick;
                }
                Some(bytes)
            }
            None => {
                forget_file(kept, &digest);
                let _ = fs::remove_file(self.dir.join(&digest));
                None
            }
        }
    }

    /// Whether the address is pinned already or `share` has room for a pin of `account`'s, asked before the fetch so
    /// that a read the bound refuses reaches no CDN; `keep` asks again under the same lock as the pin.
    fn may_pin(&self, url: &LibraryUrl, account: &str, share: Share) -> bool {
        let mut guard = lock(&self.kept);
        let kept = guard.get_or_insert_with(|| self.read_kept());
        kept.pins.contains_key(url.as_str()) || share.has_room(kept, account)
    }

    async fn fetch_and_keep(
        &self,
        url: &LibraryUrl,
        account: &str,
        share: Share,
    ) -> Result<Served, NotServed> {
        let bytes = match self.source.fetch(url).await {
            Fetched::Bytes(bytes) if bytes.len() <= limits::LIBRARY_FILE_BYTES => bytes,
            Fetched::Bytes(_) | Fetched::TooLarge => return Err(NotServed::TooLarge),
            Fetched::NotFound => return Err(NotServed::NotFound),
            Fetched::Unavailable => return Err(NotServed::Unavailable),
        };
        let digest = hex_digest(&bytes);
        self.keep(url, account, &digest, &bytes, share)?;
        Ok(served(bytes, url))
    }

    /// Pins the bytes to the address, counted against `account`, or refuses them when the address is pinned to others or
    /// `share` has no room for one more of `account`'s, and keeps the file.
    fn keep(
        &self,
        url: &LibraryUrl,
        account: &str,
        digest: &str,
        bytes: &[u8],
        share: Share,
    ) -> Result<(), NotServed> {
        let mut guard = lock(&self.kept);
        let kept = guard.get_or_insert_with(|| self.read_kept());
        match kept.pins.get(url.as_str()) {
            Some(pinned) if pinned != digest => {
                (self.log)(&format!(
                    "agency: page library {}: the CDN answered other bytes than the ones first served; they are not served",
                    url.as_str()
                ));
                return Err(NotServed::Changed);
            }
            Some(_) => {}
            None if !share.has_room(kept, account) => return Err(NotServed::Unavailable),
            None => {
                let count = pins_of(kept, account);
                kept.pins.insert(url.as_str().to_owned(), digest.to_owned());
                kept.counts.insert(account.to_owned(), count + 1);
                if self.write_pins(kept).is_err() {
                    kept.pins.remove(url.as_str());
                    set_count(kept, account, count);
                    return Err(NotServed::Unavailable);
                }
            }
        }
        if self.write_file(digest, bytes).is_ok() {
            kept.tick += 1;
            let size = bytes.len() as u64;
            if kept
                .files
                .insert(digest.to_owned(), (size, kept.tick))
                .is_none()
            {
                kept.total += size;
            }
            self.let_go_beyond_the_bound(kept, digest);
        }
        Ok(())
    }

    /// Removes the least recently served files, never `keep`, while the files pass the bound. Their pins stay.
    fn let_go_beyond_the_bound(&self, kept: &mut Kept, keep: &str) {
        while kept.total > self.cache_bytes {
            let oldest = kept
                .files
                .iter()
                .filter(|(digest, _)| digest.as_str() != keep)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(digest, _)| digest.clone());
            let Some(oldest) = oldest else {
                break;
            };
            forget_file(kept, &oldest);
            let _ = fs::remove_file(self.dir.join(&oldest));
        }
    }

    fn read_kept(&self) -> Kept {
        let file = fs::read_to_string(self.dir.join(PINS))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let (pins, counts) = match file {
            Some(PinsFile::Counted { pins, counts }) => (pins, counts),
            Some(PinsFile::PinsAlone(pins)) => (pins, BTreeMap::new()),
            None => (BTreeMap::new(), BTreeMap::new()),
        };
        let mut kept = Kept {
            counts,
            ..Kept::default()
        };
        for digest in pins.values() {
            let size = fs::metadata(self.dir.join(digest)).map(|meta| meta.len());
            if let Ok(size) = size {
                if kept.files.insert(digest.clone(), (size, 0)).is_none() {
                    kept.total += size;
                }
            }
        }
        kept.pins = pins;
        kept
    }

    fn make_dir(&self) -> std::io::Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.dir)
    }

    fn write_pins(&self, kept: &Kept) -> std::io::Result<()> {
        let written = PinsWritten {
            pins: &kept.pins,
            counts: &kept.counts,
        };
        let text = serde_json::to_string_pretty(&written).map_err(std::io::Error::other)?;
        self.write_synced(PINS, text.as_bytes())
    }

    fn write_file(&self, digest: &str, bytes: &[u8]) -> std::io::Result<()> {
        self.write_synced(digest, bytes)
    }

    /// Writes `bytes` to `name` in the store through a file next to it, synced, then renamed over it.
    fn write_synced(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        self.make_dir()?;
        let path = self.dir.join(name);
        let tmp = crate::files::temp_path(&path);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, &path)?;
        fs::File::open(&self.dir)?.sync_all()
    }
}

/// Whose bounds a read's new pin is within.
#[derive(Clone, Copy)]
enum Share {
    /// The node's owner: `MOST_PINS` of its own.
    Owner,
    /// A guest: `MOST_GUEST_PINS` of its own, within `MOST_GUESTS_PINS` for the guests together.
    Guest,
}

impl Share {
    /// Whether one more pin of `key`'s stays within the bounds.
    fn has_room(self, kept: &Kept, key: &str) -> bool {
        match self {
            Self::Owner => pins_of(kept, key) < MOST_PINS,
            Self::Guest => {
                pins_of(kept, key) < MOST_GUEST_PINS && guests_pins(kept) < MOST_GUESTS_PINS
            }
        }
    }
}

/// How many pins the guests' reads made together: the counts by a guest's key (`guest_key`), which alone holds a `/`.
fn guests_pins(kept: &Kept) -> usize {
    kept.counts
        .iter()
        .filter(|(key, _)| key.contains('/'))
        .map(|(_, count)| count)
        .sum()
}

/// How many of the pins `account`'s reads made.
fn pins_of(kept: &Kept, account: &str) -> usize {
    kept.counts.get(account).copied().unwrap_or(0)
}

/// Sets `account`'s count of pins, keeping no entry for a member with none.
fn set_count(kept: &mut Kept, account: &str, count: usize) {
    if count == 0 {
        kept.counts.remove(account);
    } else {
        kept.counts.insert(account.to_owned(), count);
    }
}

fn forget_file(kept: &mut Kept, digest: &str) {
    if let Some((size, _)) = kept.files.remove(digest) {
        kept.total -= size;
    }
}

/// What a guest's reads and pins are counted by: `<org>/<member>`. An id holds no `/`, so it is never an account's id, by
/// which the owner's are counted.
fn guest_key(guest: &GuestRef) -> String {
    format!("{}/{}", guest.org, guest.member)
}

fn served(bytes: Vec<u8>, url: &LibraryUrl) -> Served {
    Served {
        bytes,
        kind: url.kind(),
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests;
