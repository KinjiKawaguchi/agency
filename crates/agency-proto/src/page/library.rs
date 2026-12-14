//! The address of a library a request's page may load: one file of one exact version of a package, on one of three
//! public CDNs, in the one path form each has for it. The owner's home node fetches it by this address and serves it to
//! the clients, so that no client reaches a library's CDN (`docs/protocol.md`, "Request pages"). An address is
//! taken only when it matches the grammar below whole; it is never repaired, decoded or completed.
//!
//! - `https://cdn.jsdelivr.net/npm/<name>@<version>/<file>`
//! - `https://unpkg.com/<name>@<version>/<file>`
//! - `https://cdnjs.cloudflare.com/ajax/libs/<library>/<version>/<file>`
//!
//! `<name>` is an npm package name (`[a-z0-9][a-z0-9._-]*`, with an optional `@<scope>/` of the same form),
//! `<library>` a cdnjs name (`[A-Za-z0-9][A-Za-z0-9._-]*`), `<version>` an exact semantic version (no range, tag or
//! build metadata; a pre-release is exact), and `<file>` one to ten segments of `[A-Za-z0-9._-]` that do not start
//! with a dot, the last of which ends in `.js`, `.mjs`, `.css` or `.woff2`. No query, fragment, `%`, `+`, `//`, `..`,
//! user, port or upper-case host: the forms that make a CDN build code on request or read a source the author
//! controls (`/gh/`, `/combine/`, `+esm`, `?module`) do not match.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The longest address taken, in bytes.
pub const LIBRARY_URL: usize = 300;
/// The most segments of a library's file path.
const FILE_SEGMENTS: usize = 10;
/// The longest package name, scope included, as npm has it.
const NAME: usize = 214;
/// The longest segment of a version or a file path.
const SEGMENT: usize = 100;

/// The CDNs a page's libraries come from, each with the one path form taken for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryHost {
    Jsdelivr,
    Unpkg,
    Cdnjs,
}

impl LibraryHost {
    pub const ALL: [Self; 3] = [Self::Jsdelivr, Self::Unpkg, Self::Cdnjs];

    /// The host name, which the node connects to.
    pub fn name(self) -> &'static str {
        match self {
            Self::Jsdelivr => "cdn.jsdelivr.net",
            Self::Unpkg => "unpkg.com",
            Self::Cdnjs => "cdnjs.cloudflare.com",
        }
    }

    /// The text every address on this host begins with, through the `/` before the package.
    fn prefix(self) -> &'static str {
        match self {
            Self::Jsdelivr => "https://cdn.jsdelivr.net/npm/",
            Self::Unpkg => "https://unpkg.com/",
            Self::Cdnjs => "https://cdnjs.cloudflare.com/ajax/libs/",
        }
    }

    /// The segments of the path before the package's own.
    fn base_segments(self) -> &'static [&'static str] {
        match self {
            Self::Jsdelivr => &["npm"],
            Self::Unpkg => &[],
            Self::Cdnjs => &["ajax", "libs"],
        }
    }
}

/// What a library's file is, by its extension: how a client gives it to a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LibraryKind {
    /// `.js` or `.mjs`.
    Script,
    /// `.css`.
    Style,
    /// `.woff2`.
    Font,
}

impl LibraryKind {
    fn of(file: &str) -> Option<Self> {
        let (_, extension) = file.rsplit_once('.')?;
        match extension {
            "js" | "mjs" => Some(Self::Script),
            "css" => Some(Self::Style),
            "woff2" => Some(Self::Font),
            _ => None,
        }
    }
}

/// An address that matched the grammar whole. It holds the text as given, and the segments it was read into, which
/// the node builds its own address from, one segment at a time.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LibraryUrl {
    text: String,
    host: LibraryHost,
    /// The segments of the path after the host's base segments: the package (with its version), then the file.
    segments: Vec<String>,
    kind: LibraryKind,
}

impl LibraryUrl {
    /// The address, when `text` matches the grammar whole. The refusal names the rule it broke, never the text.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > LIBRARY_URL {
            return Err(format!(
                "a library's address is longer than {LIBRARY_URL} bytes"
            ));
        }
        if !text.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err("a library's address holds a character that is not printable ASCII".into());
        }
        let (host, rest) = LibraryHost::ALL
            .into_iter()
            .find_map(|host| text.strip_prefix(host.prefix()).map(|rest| (host, rest)))
            .ok_or("a library's address is not on cdn.jsdelivr.net/npm, unpkg.com or cdnjs.cloudflare.com/ajax/libs")?;
        let segments: Vec<&str> = rest.split('/').collect();
        let file_from = match host {
            LibraryHost::Jsdelivr | LibraryHost::Unpkg => npm_package(&segments)?,
            LibraryHost::Cdnjs => cdnjs_package(&segments)?,
        };
        let file = &segments[file_from..];
        check_file(file)?;
        let last = file.last().copied().unwrap_or_default();
        let kind = LibraryKind::of(last)
            .ok_or("a library's file does not end in .js, .mjs, .css or .woff2")?;
        Ok(Self {
            text: text.to_owned(),
            host,
            segments: segments.into_iter().map(str::to_owned).collect(),
            kind,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn host(&self) -> LibraryHost {
        self.host
    }

    pub fn kind(&self) -> LibraryKind {
        self.kind
    }

    /// Every segment of the path, the host's base segments first, as the node puts them into the address it sends.
    pub fn path_segments(&self) -> Vec<&str> {
        self.host
            .base_segments()
            .iter()
            .copied()
            .chain(self.segments.iter().map(String::as_str))
            .collect()
    }

    /// Whether `html` names this library: its address is in the text as a whole, and does not go on in the bytes
    /// of a name (`.js` in `.js.css`, or a longer path), which would be another file's address.
    pub fn is_named_in(&self, html: &str) -> bool {
        let address = self.as_str();
        html.match_indices(address).any(|(at, _)| {
            let after = html.as_bytes().get(at + address.len());
            after.is_none_or(|byte| !continues_a_name(*byte))
        })
    }
}

/// A byte that goes on a file's name or path: the file bytes, a path's slash, or an escape.
fn continues_a_name(byte: u8) -> bool {
    is_file_byte(byte) || matches!(byte, b'/' | b'%' | b'+')
}

/// `<name>@<version>` or `@<scope>/<name>@<version>`: the index of the first segment of the file.
fn npm_package(segments: &[&str]) -> Result<usize, String> {
    let first = segments.first().copied().unwrap_or_default();
    let (scope, named, file_from) = match first.strip_prefix('@') {
        Some(scope) => (Some(scope), segments.get(1).copied().unwrap_or_default(), 2),
        None => (None, first, 1),
    };
    let (name, version) = named
        .split_once('@')
        .ok_or("a library's package has no exact version (<name>@<x.y.z>)")?;
    let is_name = |part: &str| {
        part.bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            && part.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'-')
            })
    };
    if !scope.is_none_or(is_name) || !is_name(name) {
        return Err("a library's package name is not an npm name".into());
    }
    let full = scope.map_or(0, |scope| scope.len() + 2) + name.len();
    if full > NAME {
        return Err(format!(
            "a library's package name is longer than {NAME} bytes"
        ));
    }
    check_version(version)?;
    Ok(file_from)
}

/// `<library>/<version>`: the index of the first segment of the file.
fn cdnjs_package(segments: &[&str]) -> Result<usize, String> {
    let library = segments.first().copied().unwrap_or_default();
    let is_library = library.len() <= SEGMENT
        && library
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && library.bytes().all(is_file_byte);
    if !is_library {
        return Err("a library's name on cdnjs is not a cdnjs name".into());
    }
    check_version(segments.get(1).copied().unwrap_or_default())?;
    Ok(2)
}

/// `MAJOR.MINOR.PATCH`, each a number with no leading zero, with an optional `-<pre-release>` of dot-separated
/// identifiers of `[0-9A-Za-z-]` (a numeric one with no leading zero). No `+` build metadata, range, tag or `v`.
fn check_version(version: &str) -> Result<(), String> {
    let refused = || Err("a library's version is not an exact version (x.y.z)".to_owned());
    if version.len() > SEGMENT {
        return refused();
    }
    let (core, pre_release) = match version.split_once('-') {
        Some((core, pre_release)) => (core, Some(pre_release)),
        None => (version, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    if numbers.len() != 3 || !numbers.iter().all(|number| is_number(number)) {
        return refused();
    }
    let is_pre_release = pre_release.is_none_or(|pre_release| {
        pre_release.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && (!part.bytes().all(|byte| byte.is_ascii_digit()) || is_number(part))
        })
    });
    if !is_pre_release {
        return refused();
    }
    Ok(())
}

/// Digits, with no leading zero but for `0` itself.
fn is_number(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'))
}

fn is_file_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// One to `FILE_SEGMENTS` segments of `[A-Za-z0-9._-]`, none empty and none starting with a dot (so no `.` or `..`).
fn check_file(file: &[&str]) -> Result<(), String> {
    if file.is_empty() || file.len() > FILE_SEGMENTS {
        return Err(format!(
            "a library's file path has no segment or more than {FILE_SEGMENTS}"
        ));
    }
    let is_segment = |segment: &&str| {
        !segment.is_empty()
            && segment.len() <= SEGMENT
            && !segment.starts_with('.')
            && segment.bytes().all(is_file_byte)
    };
    if !file.iter().all(is_segment) {
        return Err("a library's file path has a segment that is empty, starts with a dot, or holds a character other than A-Z, a-z, 0-9, '.', '_' and '-'".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
