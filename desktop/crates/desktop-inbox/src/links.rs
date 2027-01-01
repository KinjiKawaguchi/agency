//! The web addresses in an author's text that may be opened, by the rule every client keeps (agency#2307; the web's
//! `web/src/shared/ui/links/linkPieces.ts` and `linkTarget.ts`, the Apple app's `LinkTarget`).
//!
//! A link is an `http` or `https` address as it was written, and its words are its address, so it cannot read as
//! another. Its authority, as written, is a host of letters, digits, dots and hyphens and an optional port, and nothing
//! else: no user name or password (`https://a.test@b.test/` reads as `a.test` and opens `b.test`), no escape, no bracket
//! and no backslash. The host the reader sees is the host opened: the parser's reading of the address (the URL
//! standard's, as a browser reads it) must give back that host as it was written, so a number in any shorthand (`127.1`)
//! is no link, and four decimal parts are. A link never leads to this machine, a private, link-local, shared or reserved
//! network, `localhost`, or a name of one label or of a network that is not the internet's (`.local`, `.home.arpa`,
//! `.internal`, `.lan`). Anything else stays the words as written.
use std::ops::Range;
use url::{Host, Url};

/// Names that are not the internet's: they lead to the reader's own network or machine, or to nothing.
const PRIVATE_NAME_SUFFIXES: [&str; 5] = ["localhost", "local", "home.arpa", "internal", "lan"];

/// A link in a text: where its words are, and the address it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The byte range of the address, as written, in the text.
    pub range: Range<usize>,
    /// The address to open.
    pub target: String,
}

/// The characters a URL may hold, as the address is written.
fn is_address_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&byte)
}

/// Whether `http://` or `https://`, in any case, starts `bytes`.
fn starts_with_scheme(bytes: &[u8]) -> bool {
    let rest = match bytes.get(..4) {
        Some(http) if http.eq_ignore_ascii_case(b"http") => &bytes[4..],
        _ => return false,
    };
    let rest = match rest.first() {
        Some(s) if s.eq_ignore_ascii_case(&b's') => &rest[1..],
        _ => rest,
    };
    rest.starts_with(b"://")
}

/// Each web address written in the text: the scheme, `://` and the characters a URL may hold, one after another (the
/// scheme's own characters are among them).
fn addresses(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = (from..bytes.len()).find(|at| starts_with_scheme(&bytes[*at..])) {
        let end = start
            + bytes[start..]
                .iter()
                .take_while(|byte| is_address_byte(**byte))
                .count();
        found.push(start..end);
        from = end;
    }
    found
}

/// What stands between `://` and the first `/`, `?` or `#` of an address written with `://`: where the user name, the
/// host and the port are.
pub fn authority_of(address: &str) -> &str {
    let rest = address.find("://").map_or("", |at| &address[at + 3..]);
    rest.find(['/', '?', '#']).map_or(rest, |end| &rest[..end])
}

/// The punctuation that ends a sentence after an address, and a closing bracket that nothing in the address opened,
/// are not part of it.
fn ends_sentence(address: &str) -> bool {
    let count = |wanted: char| address.chars().filter(|each| *each == wanted).count();
    match address.chars().last() {
        Some('.' | ',' | ';' | ':' | '!' | '?' | '\'') => true,
        Some(')') => count(')') > count('('),
        Some(']') => count(']') > count('['),
        _ => false,
    }
}

/// What may follow an address that ends in its host: Unicode White_Space, the end of the text, the punctuation that
/// ends a sentence, or a closing bracket. A list of what may follow, not of what may not: anything else may be read as
/// more of the host than is opened.
fn ends_a_host(after: &str) -> bool {
    after
        .chars()
        .next()
        .is_none_or(|next| next.is_whitespace() || ".,;:!?'\")]}".contains(next))
}

/// The host and the port, as written: letters, digits, dots and hyphens, then a colon and digits or nothing.
fn plain_name(authority: &str) -> Option<&str> {
    let (name, port) = authority.split_once(':').unwrap_or((authority, "1"));
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
    let is_port = !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit());
    (is_name && is_port).then_some(name)
}

/// Labels between the dots are not empty and do not begin or end with a hyphen; one trailing dot (a name written
/// absolute) is allowed.
fn has_plain_labels(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    name.split('.')
        .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'))
}

/// `0/8`, `10/8`, `100.64/10`, `127/8`, `169.254/16`, `172.16/12`, `192.168/16`, `198.18/15`, `224/4` and `240/4`.
fn is_reserved([first, second, ..]: [u8; 4]) -> bool {
    match first {
        0 | 10 | 127 | 224.. => true,
        169 => second == 254,
        192 => second == 168,
        172 => (16..=31).contains(&second),
        100 => (64..=127).contains(&second),
        198 => second == 18 || second == 19,
        _ => false,
    }
}

/// Whether a host, as the parser read it, is a name or an address of the internet.
fn is_public_host(host: Host<&str>) -> bool {
    match host {
        Host::Ipv4(address) => !is_reserved(address.octets()),
        Host::Ipv6(_) => false,
        Host::Domain(name) => {
            let bare = name.strip_suffix('.').unwrap_or(name);
            bare.contains('.')
                && !PRIVATE_NAME_SUFFIXES
                    .iter()
                    .any(|suffix| bare == *suffix || bare.ends_with(&format!(".{suffix}")))
        }
    }
}

/// The URL a written address names, or none when it is not one that may be opened.
pub fn openable_url(written: &str) -> Option<Url> {
    let url = Url::parse(written).ok()?;
    let name = plain_name(authority_of(written))?;
    let is_web = matches!(url.scheme(), "http" | "https");
    let is_seen =
        url.host_str() == Some(name.to_ascii_lowercase().as_str()) && has_plain_labels(name);
    (is_web && is_seen && is_public_host(url.host()?)).then_some(url)
}

/// The address written at the start of `found`, as its length and the URL it opens, or none when it may not be
/// opened. An address that ends in its host is a link only when what follows it ends a host.
fn address_in(found: &str, after: &str) -> Option<(usize, Url)> {
    let is_host_only = found.len() == found.find("://")? + 3 + authority_of(found).len();
    if is_host_only && !ends_a_host(after) {
        return None;
    }
    let mut written = found;
    while ends_sentence(written) {
        written = &written[..written.len() - 1];
    }
    Some((written.len(), openable_url(written)?))
}

/// The links of a text: the web addresses in it that may be opened, each where it is written, in order.
pub fn links(text: &str) -> Vec<Link> {
    addresses(text)
        .into_iter()
        .filter_map(|found| {
            let (length, url) = address_in(&text[found.clone()], &text[found.end..])?;
            Some(Link {
                range: found.start..found.start + length,
                target: url.into(),
            })
        })
        .collect()
}
