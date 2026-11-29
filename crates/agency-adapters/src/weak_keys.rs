//! Weak keys in what a node kept (agency#1014). A node reads no Ed25519 public key of small order, nor one written
//! otherwise than as its canonical text, so a file that holds one (written by a node of an older release, which took it) no longer parses: the node does not read the
//! file, as it reads no file it cannot parse, and leaves it as it is. This says which files they are, so that it is
//! not silent: `agency status` and the start of `agency serve` list them.
use agency_proto::keys::is_refused_encoding;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// A directory of what the node writes for others to read, never a store of keys: its logs, metrics and usage.
const SKIPPED: [&str; 3] = ["logs", "metrics", "usage"];
/// The largest file looked into: the node keeps no file of keys this large.
const LARGEST_FILE: u64 = 8 * 1024 * 1024;
/// The most files named, so that a data directory full of them says so in a few lines.
const MOST_NAMED: usize = 20;

/// The text of an Ed25519 key is 44 characters (32 bytes in padded base64).
fn holds_weak_key(value: &Value) -> bool {
    match value {
        Value::String(text) => text.len() == 44 && is_refused_encoding(text),
        Value::Array(items) => items.iter().any(holds_weak_key),
        Value::Object(fields) => fields.values().any(holds_weak_key),
        _ => false,
    }
}

fn collect(dir: &Path, root: &Path, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name();
            if dir == root && SKIPPED.iter().any(|skipped| name == *skipped) {
                continue;
            }
            collect(&path, root, found);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
            && entry
                .metadata()
                .is_ok_and(|meta| meta.len() <= LARGEST_FILE)
        {
            let weak = fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|value| holds_weak_key(&value));
            if weak {
                let shown = path.strip_prefix(root).unwrap_or(&path);
                found.push(shown.display().to_string());
            }
        }
    }
}

/// What to do about the file: never to remove a file that holds what the node has of an org or of a person, which is
/// all that is left of it here.
fn advice(file: &str) -> &'static str {
    if file.starts_with("orgs/") {
        "A version signed by a node of an older release holds it. This node does not read the file, so the org is missing here; the file is left as it is and must not be removed. Have the root's node sign a new version without that key, update this node, and restart it."
    } else if file == "device-requests.json" {
        "This node does not read the file, so the requests in it are missing here. Remove the file, and have the device ask again with another key."
    } else {
        "This node does not read the file, so what it holds is missing here; it is left as it is. Replace the key at its source."
    }
}

/// What to tell the owner about the files of the data directory `root` that hold a public key this node does not read: a line for each
/// (at most `MOST_NAMED`, then a line for the rest). Empty when there is none.
pub fn lines(root: &Path) -> Vec<String> {
    let mut found = vec![];
    collect(root, root, &mut found);
    let extra = found.len().saturating_sub(MOST_NAMED);
    let mut lines: Vec<String> = found
        .iter()
        .take(MOST_NAMED)
        .map(|file| format!("{file} holds a public key this node does not read (a point of small order, or not written as its canonical text). {}", advice(file)))
        .collect();
    if extra > 0 {
        lines.push(format!(
            "{extra} more files hold a public key this node does not read."
        ));
    }
    lines
}
