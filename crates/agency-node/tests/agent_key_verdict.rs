//! `agency agent-key sign-verdict` and `verify-verdict` (agency#4354): a reader signs its `PASS` on one head of a pull
//! request with its agent key, and the merge machine checks the line with the reader's public key. Both run with no
//! data directory and no node. The vectors of `testdata/verdict.vectors.json` go through the command, so that it and
//! the protocol's code cannot disagree.
mod common;

use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

struct Output {
    code: i32,
    said: String,
    wrong: String,
}

fn agency(home: &Path, args: &[&str]) -> Output {
    let output = common::agency_in(&home.join("data"))
        .args(args)
        .output()
        .unwrap();
    Output {
        code: output.status.code().unwrap_or(-1),
        said: String::from_utf8(output.stdout).unwrap(),
        wrong: String::from_utf8(output.stderr).unwrap(),
    }
}

/// A key file of the seed in `testdata/verdict.vectors.json`, in a directory only its account reads.
fn reader_key(home: &Path) -> (PathBuf, String) {
    let vectors: Value =
        serde_json::from_str(&std::fs::read_to_string(vectors_path()).unwrap()).unwrap();
    let seed: Vec<u8> = (0..32)
        .map(|i| {
            u8::from_str_radix(&vectors["seed"].as_str().unwrap()[2 * i..2 * i + 2], 16).unwrap()
        })
        .collect();
    let encoded = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(seed)
    };
    let dir = home.join("keys");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let file = dir.join("reader.key");
    std::fs::write(&file, format!("{encoded}\n")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    (file, vectors["publicKey"].as_str().unwrap().to_owned())
}

fn vectors_path() -> String {
    format!(
        "{}/../../testdata/verdict.vectors.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn sign(home: &Path, key: &Path, head: &str, verdict: &str) -> Output {
    let key = key.to_str().unwrap();
    agency(
        home,
        &[
            "agent-key",
            "sign-verdict",
            "--org",
            "acme",
            "--as",
            "AgencyRed",
            "--key",
            key,
            "--repo",
            "acme/app",
            "--pr",
            "123",
            "--head",
            head,
            "--verdict",
            verdict,
        ],
    )
}

fn verify(home: &Path, public: &str, pr: &str, head: &str, line: &str) -> Output {
    agency(
        home,
        &[
            "agent-key",
            "verify-verdict",
            "--public-key",
            public,
            "--org",
            "acme",
            "--repo",
            "acme/app",
            "--pr",
            pr,
            "--head",
            head,
            "--line",
            line,
        ],
    )
}

#[test]
fn a_line_a_reader_signs_is_taken_for_its_head_and_for_no_other() {
    let home = tempfile::tempdir().unwrap();
    let (key, public) = reader_key(home.path());
    let signed = sign(home.path(), &key, HEAD, "PASS");
    assert_eq!(signed.code, 0, "{}", signed.wrong);
    let line = signed.said.trim_end();
    assert!(
        line.starts_with(&format!("PASS (AgencyRed) at {HEAD} sig:")),
        "{line}"
    );
    assert_eq!(verify(home.path(), &public, "123", HEAD, line).code, 0);
    let other_head = "f".repeat(40);
    for (pr, head) in [("124", HEAD), ("123", other_head.as_str())] {
        let refused = verify(home.path(), &public, pr, head, line);
        assert_eq!(refused.code, 1, "{}", refused.wrong);
        assert!(
            !refused.wrong.contains(line),
            "the reason does not repeat the line"
        );
    }
}

#[test]
fn the_key_is_in_no_output_and_a_key_file_others_can_read_is_not_used() {
    let home = tempfile::tempdir().unwrap();
    let (key, _) = reader_key(home.path());
    let encoded = std::fs::read_to_string(&key).unwrap().trim().to_owned();
    for head in [HEAD, "short"] {
        let said = sign(home.path(), &key, head, "PASS");
        assert!(!said.said.contains(&encoded) && !said.wrong.contains(&encoded));
    }
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
    let said = sign(home.path(), &key, HEAD, "PASS");
    assert_eq!(said.code, 1, "{}", said.wrong);
    assert!(said.said.is_empty());
    assert!(!said.wrong.contains(&encoded));
}

#[test]
fn nothing_but_a_pass_for_a_whole_head_is_signed() {
    let home = tempfile::tempdir().unwrap();
    let (key, _) = reader_key(home.path());
    for (head, verdict) in [
        ("short", "PASS"),
        (&HEAD.to_uppercase(), "PASS"),
        (HEAD, "FAIL"),
        (HEAD, "pass"),
    ] {
        let said = sign(home.path(), &key, head, verdict);
        assert_ne!(said.code, 0, "{head} {verdict}");
        assert!(said.said.is_empty(), "{head} {verdict}");
    }
}

#[test]
fn every_vector_is_taken_or_refused_as_the_protocol_says() {
    let home = tempfile::tempdir().unwrap();
    let vectors: Value =
        serde_json::from_str(&std::fs::read_to_string(vectors_path()).unwrap()).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert!(cases.len() >= 15);
    for case in cases {
        let text = |field: &str| case[field].as_str().unwrap();
        let args = [
            "agent-key",
            "verify-verdict",
            "--public-key",
            text("publicKey"),
            "--org",
            text("org"),
            "--repo",
            text("repo"),
            "--pr",
            &case["pr"].to_string(),
            "--head",
            text("head"),
            "--line",
            text("line"),
        ];
        let said = agency(home.path(), &args);
        let expected = if case["valid"].as_bool().unwrap() {
            0
        } else {
            1
        };
        assert_eq!(said.code, expected, "{}: {}", case["name"], said.wrong);
    }
}
