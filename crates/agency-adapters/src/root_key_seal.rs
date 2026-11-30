//! A root key's file kept under a passphrase: the seed sealed with XChaCha20-Poly1305 under a key that scrypt makes
//! from the passphrase and a random salt. The file is JSON, so it can be told from a plain key file (base64 text) at
//! a glance, and it holds the parameters it was made with, so that a later release can raise them and still read it.
//!
//! The passphrase is never written: not in the file, not in a log, not in an error. The key made from it, the seed,
//! and the passphrase are wiped when they are dropped (`zeroize`). What is bound to the sealed bytes as associated
//! data is the format, the org, and the key's fingerprint, so a file moved to another org's directory, or renamed to
//! another key's, does not open.
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// What the file says it is.
pub const FORMAT: &str = "agency/root-key/passphrase/v1";

/// The scrypt cost a new file is made with: 2^17 blocks of 8 x 128 bytes is 128 MiB, and about a third of a second
/// on a machine of today. The cost of one guess is what a weak passphrase is protected by.
const LOG_N: u8 = 17;
const R: u32 = 8;
const P: u32 = 1;

/// The cost a file may name and still be opened. A file that asks for more is not opened, so that a file that was
/// made to cost a machine all its memory cannot be used to stop one, and one that asks for less is not a file this
/// release made.
const LOG_N_RANGE: std::ops::RangeInclusive<u8> = 14..=20;
const MOST_R: u32 = 16;
const MOST_P: u32 = 4;
/// What the three together may cost, since each alone within its range still multiplies to far more than a file made
/// here (logN 20, r 16, p 4 allocates 2 GiB and takes sixty-four times as long): the work, p times r times 2^logN, at
/// most twice a new file's, checked before scrypt runs. Memory is 128 bytes times r times 2^logN, so with p at least 1
/// it is at most 256 MiB, twice a new file's.
const MOST_WORK: u64 = 2 * (P as u64) * (R as u64) * (1u64 << LOG_N);

const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 24;

/// What `open` says when it cannot: one thing for a wrong passphrase and a damaged file alike, since telling them
/// apart would help whoever guesses.
pub const WRONG_OR_DAMAGED: &str = "the passphrase is wrong, or the file is damaged";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sealed {
    format: String,
    log_n: u8,
    r: u32,
    p: u32,
    salt: String,
    nonce: String,
    sealed: String,
}

/// A passphrase, wiped when dropped. It has no `Debug` and no `Display`, so it cannot be printed by mistake.
pub struct Passphrase(Zeroizing<String>);

impl Passphrase {
    pub fn new(text: String) -> Self {
        Self(Zeroizing::new(text))
    }

    fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether two passphrases are the same text.
    pub fn is_same_as(&self, other: &Passphrase) -> bool {
        self.bytes() == other.bytes()
    }
}

/// Whether the text of a key file is one this module wrote.
pub fn is_sealed(text: &str) -> bool {
    text.trim_start().starts_with('{')
}

/// What the file is bound to: the format, the org, and the key's fingerprint.
fn bound_to(org: &str, fingerprint: &str) -> Vec<u8> {
    format!("{FORMAT}\n{org}\n{fingerprint}").into_bytes()
}

fn derive(
    passphrase: &Passphrase,
    salt: &[u8],
    log_n: u8,
    r: u32,
    p: u32,
) -> Result<Zeroizing<[u8; 32]>, String> {
    let params = scrypt::Params::new(log_n, r, p)
        .map_err(|_| "the key file names a cost this release cannot use".to_owned())?;
    let mut key = Zeroizing::new([0u8; 32]);
    scrypt::scrypt(passphrase.bytes(), salt, &params, key.as_mut_slice())
        .map_err(|_| "the key could not be made from the passphrase".to_owned())?;
    Ok(key)
}

/// The file text that keeps `secret` (the seed as text) under `passphrase`, bound to `org` and `fingerprint`.
pub fn seal(
    secret: &[u8],
    passphrase: &Passphrase,
    org: &str,
    fingerprint: &str,
) -> Result<String, String> {
    let mut salt = [0u8; SALT_BYTES];
    let mut nonce = [0u8; NONCE_BYTES];
    getrandom::fill(&mut salt).map_err(|_| "the system gave no random bytes".to_owned())?;
    getrandom::fill(&mut nonce).map_err(|_| "the system gave no random bytes".to_owned())?;
    seal_with(
        secret,
        passphrase,
        org,
        fingerprint,
        salt,
        nonce,
        (LOG_N, R, P),
    )
}

fn seal_with(
    secret: &[u8],
    passphrase: &Passphrase,
    org: &str,
    fingerprint: &str,
    salt: [u8; SALT_BYTES],
    nonce: [u8; NONCE_BYTES],
    (log_n, r, p): (u8, u32, u32),
) -> Result<String, String> {
    let key = derive(passphrase, &salt, log_n, r, p)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_slice())
        .map_err(|_| "the key could not be sealed".to_owned())?;
    let sealed = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: secret,
                aad: &bound_to(org, fingerprint),
            },
        )
        .map_err(|_| "the key could not be sealed".to_owned())?;
    let file = Sealed {
        format: FORMAT.to_owned(),
        log_n,
        r,
        p,
        salt: B64.encode(salt),
        nonce: B64.encode(nonce),
        sealed: B64.encode(sealed),
    };
    serde_json::to_string(&file)
        .map(|text| text + "\n")
        .map_err(|_| "the key file could not be written".to_owned())
}

/// The seed that `text` keeps, when `passphrase` opens it for `org` and `fingerprint`. A reason that holds no secret
/// otherwise: a file that is not this format, a cost it may not name, or `WRONG_OR_DAMAGED`.
pub fn open(
    text: &str,
    passphrase: &Passphrase,
    org: &str,
    fingerprint: &str,
) -> Result<Zeroizing<Vec<u8>>, String> {
    let file: Sealed = serde_json::from_str(text)
        .map_err(|_| "the key file is not one this release reads".to_owned())?;
    if file.format != FORMAT {
        return Err("the key file is of a format this release does not read".to_owned());
    }
    if !LOG_N_RANGE.contains(&file.log_n)
        || file.r == 0
        || file.r > MOST_R
        || file.p == 0
        || file.p > MOST_P
    {
        return Err("the key file names a cost this release does not use".to_owned());
    }
    if u64::from(file.p) * u64::from(file.r) * (1u64 << file.log_n) > MOST_WORK {
        return Err("the key file names a cost this release does not use".to_owned());
    }
    let salt = B64
        .decode(&file.salt)
        .map_err(|_| WRONG_OR_DAMAGED.to_owned())?;
    let nonce = B64
        .decode(&file.nonce)
        .map_err(|_| WRONG_OR_DAMAGED.to_owned())?;
    let sealed = B64
        .decode(&file.sealed)
        .map_err(|_| WRONG_OR_DAMAGED.to_owned())?;
    if salt.len() != SALT_BYTES || nonce.len() != NONCE_BYTES {
        return Err(WRONG_OR_DAMAGED.to_owned());
    }
    let key = derive(passphrase, &salt, file.log_n, file.r, file.p)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_slice())
        .map_err(|_| WRONG_OR_DAMAGED.to_owned())?;
    let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| WRONG_OR_DAMAGED.to_owned())?;
    cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &sealed,
                aad: &bound_to(org, fingerprint),
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| WRONG_OR_DAMAGED.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "c2VlZC1vZi10aGUtcm9vdC1rZXktdGhhdC1pcy1zZWFsZWQ=";
    const WORDS: &str = "correct horse battery staple";
    /// A cost the tests can pay many times; the one a new file is made with is checked once.
    const CHEAP: (u8, u32, u32) = (14, 8, 1);

    fn sealed() -> String {
        seal_with(
            SEED.as_bytes(),
            &Passphrase::new(WORDS.into()),
            "acme",
            "abc123",
            [7; SALT_BYTES],
            [9; NONCE_BYTES],
            CHEAP,
        )
        .unwrap()
    }

    fn open_as(text: &str, words: &str, org: &str, fingerprint: &str) -> Result<Vec<u8>, String> {
        open(text, &Passphrase::new(words.into()), org, fingerprint).map(|seed| seed.to_vec())
    }

    #[test]
    fn the_right_passphrase_opens_what_was_sealed_and_no_other_does() {
        let text = sealed();
        assert_eq!(
            open_as(&text, WORDS, "acme", "abc123").unwrap(),
            SEED.as_bytes()
        );
        for wrong in [
            "",
            "Correct horse battery staple",
            "correct horse battery staple ",
        ] {
            assert_eq!(
                open_as(&text, wrong, "acme", "abc123").unwrap_err(),
                WRONG_OR_DAMAGED,
                "{wrong:?}"
            );
        }
    }

    #[test]
    fn the_file_holds_neither_the_passphrase_nor_the_seed_and_says_how_it_was_made() {
        let text = sealed();
        assert!(!text.contains(WORDS) && !text.contains("horse"), "{text}");
        assert!(!text.contains(SEED), "{text}");
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["format"], FORMAT);
        assert_eq!(
            (
                file["logN"].as_u64(),
                file["r"].as_u64(),
                file["p"].as_u64()
            ),
            (Some(14), Some(8), Some(1))
        );
        assert!(is_sealed(&text) && !is_sealed(SEED));
    }

    #[test]
    fn a_new_file_is_made_with_the_cost_the_module_names_and_fresh_random_bytes() {
        let words = Passphrase::new(WORDS.into());
        let first = seal(SEED.as_bytes(), &words, "acme", "abc123").unwrap();
        let second = seal(SEED.as_bytes(), &words, "acme", "abc123").unwrap();
        let file: serde_json::Value = serde_json::from_str(&first).unwrap();
        let other: serde_json::Value = serde_json::from_str(&second).unwrap();
        assert_ne!(file["salt"], other["salt"], "a new salt each time");
        assert_ne!(file["nonce"], other["nonce"], "and a new nonce");
        assert_eq!(file["logN"], 17);
        assert_eq!((file["r"].as_u64(), file["p"].as_u64()), (Some(8), Some(1)));
        assert_eq!(
            open_as(&first, WORDS, "acme", "abc123").unwrap(),
            SEED.as_bytes()
        );
    }

    #[test]
    fn a_file_is_bound_to_its_org_and_its_key() {
        let text = sealed();
        assert_eq!(
            open_as(&text, WORDS, "other", "abc123").unwrap_err(),
            WRONG_OR_DAMAGED
        );
        assert_eq!(
            open_as(&text, WORDS, "acme", "abc124").unwrap_err(),
            WRONG_OR_DAMAGED
        );
    }

    #[test]
    fn a_file_that_was_changed_is_refused_and_never_opens_to_something_else() {
        let text = sealed();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        for field in ["sealed", "nonce", "salt"] {
            let mut changed = file.clone();
            let mut bytes = B64.decode(changed[field].as_str().unwrap()).unwrap();
            bytes[0] ^= 1;
            changed[field] = B64.encode(bytes).into();
            assert_eq!(
                open_as(&changed.to_string(), WORDS, "acme", "abc123").unwrap_err(),
                WRONG_OR_DAMAGED,
                "{field}"
            );
        }
        file["sealed"] = B64.encode([1u8; 10]).into();
        assert_eq!(
            open_as(&file.to_string(), WORDS, "acme", "abc123").unwrap_err(),
            WRONG_OR_DAMAGED
        );
        file["nonce"] = B64.encode([1u8; 3]).into();
        assert_eq!(
            open_as(&file.to_string(), WORDS, "acme", "abc123").unwrap_err(),
            WRONG_OR_DAMAGED
        );
        for broken in ["", "{", "{}", "[]", &text[..text.len() / 2]] {
            assert!(
                open_as(broken, WORDS, "acme", "abc123").is_err(),
                "{broken:?}"
            );
        }
    }

    #[test]
    fn a_file_made_at_twice_the_memory_or_twice_the_work_of_a_new_one_still_opens() {
        let words = Passphrase::new(WORDS.into());
        for cost in [(18, 8, 1), (17, 16, 1), (17, 8, 2)] {
            let text = seal_with(
                SEED.as_bytes(),
                &words,
                "acme",
                "abc123",
                [7; SALT_BYTES],
                [9; NONCE_BYTES],
                cost,
            )
            .unwrap();
            assert_eq!(
                open_as(&text, WORDS, "acme", "abc123").unwrap(),
                SEED.as_bytes(),
                "{cost:?}"
            );
        }
    }

    #[test]
    fn a_file_that_names_a_cost_beyond_what_a_release_uses_is_not_opened() {
        let text = sealed();
        let with = |field: &str, value: u64| {
            let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
            file[field] = value.into();
            open_as(&file.to_string(), WORDS, "acme", "abc123")
        };
        assert!(
            with("logN", 21).unwrap_err().contains("cost"),
            "too much memory"
        );
        assert!(
            with("logN", 13).unwrap_err().contains("cost"),
            "too little to be a file made here"
        );
        assert!(with("r", 17).unwrap_err().contains("cost"));
        assert!(with("r", 0).unwrap_err().contains("cost"));
        assert!(with("p", 5).unwrap_err().contains("cost"));
        assert!(with("p", 0).unwrap_err().contains("cost"));
        // Each within its range, and together too much: refused before scrypt runs (these files are not even sealed
        // with that cost).
        let together = |log_n: u64, r: u64, p: u64| {
            let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
            file["logN"] = log_n.into();
            file["r"] = r.into();
            file["p"] = p.into();
            open_as(&file.to_string(), WORDS, "acme", "abc123")
        };
        for (log_n, r, p) in [(19, 8, 1), (20, 16, 1), (17, 8, 4), (18, 8, 2), (17, 16, 2)] {
            assert!(
                together(log_n, r, p).unwrap_err().contains("cost"),
                "{log_n} {r} {p}"
            );
        }
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        file["format"] = "agency/root-key/passphrase/v0".into();
        assert!(open_as(&file.to_string(), WORDS, "acme", "abc123")
            .unwrap_err()
            .contains("format"));
        file["format"] = FORMAT.into();
        file["extra"] = "x".into();
        assert!(
            open_as(&file.to_string(), WORDS, "acme", "abc123").is_err(),
            "no unknown field"
        );
    }
}
