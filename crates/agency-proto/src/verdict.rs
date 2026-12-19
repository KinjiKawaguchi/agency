//! A reader's verdict on one head of a pull request, signed with the reader's agent key (agency#4354): the reader signs
//! the kind line `agency/v1/verdict` and the canonical JSON of the org, the repository (its owner and its name, so that a
//! fork of the same name is another repository), the pull request, the head and the verdict. The kind line keeps the signature from being reused as another kind; the body keeps it good for one
//! org, repository, pull request, head and verdict only. The line a reader posts is `PASS (<name>) at <40 hex>
//! sig:<base64>`: the merge machine checks it with `verify_line`, which holds the node's own strict Ed25519 check.
use crate::canonical::canonical_of;
use crate::ids::Id;
use crate::{AccountKey, Kind, PublicKey};
use serde::Serialize;

/// The only verdict that is signed: a `FAIL` takes a `PASS` back without a signature.
pub const PASS: &str = "PASS";

const HEAD_LENGTH: usize = 40;
const SIGNATURE_PREFIX: &str = " sig:";

/// What the signature covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verdict {
    /// The head commit of the pull request, as 40 lowercase hex characters.
    pub head: String,
    pub org: String,
    pub pr: u64,
    /// The repository as `<owner>/<name>`.
    pub repo: String,
    pub verdict: String,
}

/// A line of a comment that carries a verdict, taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerdictLine {
    pub reader: String,
    pub head: String,
    pub signature: String,
}

impl Verdict {
    /// A `PASS` of pull request `pr` of `repo` at `head`, or why the five cannot be the body of a signature.
    pub fn pass(org: &str, repo: &str, pr: u64, head: &str) -> Result<Self, String> {
        Id::parse(org).map_err(|why| format!("the org: {why}"))?;
        if !is_repo(repo) {
            return Err("the repository is `<owner>/<name>`, each of 1 to 100 letters, digits, `-`, `_` or `.`".into());
        }
        if pr == 0 {
            return Err("a pull request is numbered from 1".into());
        }
        if !is_head(head) {
            return Err(format!(
                "the head is the whole commit: {HEAD_LENGTH} lowercase hex characters"
            ));
        }
        Ok(Self {
            head: head.to_owned(),
            org: org.to_owned(),
            pr,
            repo: repo.to_owned(),
            verdict: PASS.to_owned(),
        })
    }

    /// The text the key signs: the kind line and the verdict's canonical JSON.
    pub fn signed_text(&self) -> Vec<u8> {
        Kind::Verdict.message(&canonical_of(self).expect("strings and a number are canonical JSON"))
    }

    pub fn sign(&self, key: &AccountKey) -> String {
        key.sign(&self.signed_text())
    }

    /// Whether `signature` is `key`'s over this verdict. Only an Ed25519 key signs one.
    pub fn is_signed_by(&self, key: &PublicKey, signature: &str) -> bool {
        key.is_ed25519() && key.verify(&self.signed_text(), signature)
    }

    /// The line a reader named `reader` posts: `PASS (<reader>) at <head> sig:<signature>`.
    pub fn line(&self, reader: &str, signature: &str) -> Result<String, String> {
        if !is_reader_name(reader) {
            return Err("a reader's name is 1 to 64 letters, digits, `-` or `_`".into());
        }
        Ok(format!(
            "{PASS} ({reader}) at {}{SIGNATURE_PREFIX}{signature}",
            self.head
        ))
    }

    /// Whether `line` is a `PASS` of this verdict's head that `key` signed: the head the line names is the whole head
    /// of the verdict, and the signature is over the verdict. The reason it is not never repeats the line.
    pub fn verify_line(&self, key: &PublicKey, line: &str) -> Result<(), String> {
        let line =
            parse_line(line).ok_or("the line is not `PASS (<name>) at <40 hex> sig:<base64>`")?;
        self.accepts(key, &line)
    }

    /// The decision on a line taken apart: it names this verdict's head, and `key` is an Ed25519 key whose signature
    /// over this verdict it carries (`proofs/verdict.rs`).
    pub(crate) fn accepts(&self, key: &PublicKey, line: &VerdictLine) -> Result<(), String> {
        if line.head != self.head {
            return Err("the line names another head".into());
        }
        match self.is_signed_by(key, &line.signature) {
            true => Ok(()),
            false => Err("the signature is not this key's over this verdict".into()),
        }
    }
}

/// The parts of a verdict line, or `None` when the whole of `line` is not one: no text before or after it.
pub fn parse_line(line: &str) -> Option<VerdictLine> {
    let rest = line.strip_prefix(PASS)?.strip_prefix(" (")?;
    let (reader, rest) = rest.split_once(") at ")?;
    let (head, signature) = rest.split_once(SIGNATURE_PREFIX)?;
    (is_reader_name(reader) && is_head(head) && is_base64(signature)).then(|| VerdictLine {
        reader: reader.to_owned(),
        head: head.to_owned(),
        signature: signature.to_owned(),
    })
}

fn is_head(text: &str) -> bool {
    text.len() == HEAD_LENGTH && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_reader_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_repo(text: &str) -> bool {
    let is_part = |part: &str| {
        (1..=100).contains(&part.len())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    text.split_once('/')
        .is_some_and(|(owner, name)| is_part(owner) && is_part(name))
}

fn is_base64(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

#[cfg(test)]
mod tests;
