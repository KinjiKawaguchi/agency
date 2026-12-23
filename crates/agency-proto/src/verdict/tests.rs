use super::*;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

fn verdict() -> Verdict {
    Verdict::pass("acme", "acme/app", 123, HEAD).unwrap()
}

fn key() -> AccountKey {
    AccountKey::from_seed([7; 32])
}

#[test]
fn the_text_is_the_kind_line_and_the_canonical_json() {
    let text = String::from_utf8(verdict().signed_text()).unwrap();
    assert_eq!(
        text,
        "agency/v1/verdict\n{\"head\":\"0123456789abcdef0123456789abcdef01234567\",\"org\":\"acme\",\"pr\":123,\"repo\":\"acme/app\",\"verdict\":\"PASS\"}"
    );
}

#[test]
fn a_signature_is_good_for_one_org_repository_pull_request_head_and_verdict() {
    let signature = verdict().sign(&key());
    assert!(verdict().is_signed_by(&key().public(), &signature));
    let other_head = "f".repeat(40);
    let changed = [
        Verdict {
            org: "beta".into(),
            ..verdict()
        },
        Verdict {
            repo: "acme/api".into(),
            ..verdict()
        },
        Verdict {
            repo: "mallory/app".into(),
            ..verdict()
        },
        Verdict {
            pr: 124,
            ..verdict()
        },
        Verdict {
            head: other_head,
            ..verdict()
        },
        Verdict {
            verdict: "FAIL".into(),
            ..verdict()
        },
    ];
    for other in changed {
        assert!(
            !other.is_signed_by(&key().public(), &signature),
            "{other:?}"
        );
    }
    assert!(!verdict().is_signed_by(&AccountKey::from_seed([8; 32]).public(), &signature));
}

#[test]
fn the_kind_line_keeps_a_signature_from_passing_for_another_kind() {
    let json = canonical_of(&verdict()).unwrap();
    for kind in [
        Kind::AgentCall,
        Kind::Read,
        Kind::Message,
        Kind::HeldApproval,
    ] {
        let signature = key().sign(&kind.message(&json));
        assert!(
            !verdict().is_signed_by(&key().public(), &signature),
            "{kind:?}"
        );
    }
    let signature = verdict().sign(&key());
    assert!(!key()
        .public()
        .verify(&Kind::AgentCall.message(&json), &signature));
}

#[test]
fn only_a_whole_head_a_number_and_names_are_the_body_of_a_signature() {
    for head in [
        "",
        "0123456789",
        "0123456789ABCDEF0123456789ABCDEF01234567",
        &HEAD.replace('0', "g"),
    ] {
        assert!(
            Verdict::pass("acme", "acme/app", 1, head).is_err(),
            "{head}"
        );
    }
    assert!(Verdict::pass("acme", "acme/app", 0, HEAD).is_err());
    assert!(Verdict::pass("Acme Inc", "acme/app", 1, HEAD).is_err());
    for repo in [
        "",
        "app",
        "a/b/c",
        "/app",
        "acme/",
        "a b/app",
        "acme/a\"b",
        "acme/../app",
    ] {
        assert!(Verdict::pass("acme", repo, 1, HEAD).is_err(), "{repo}");
    }
}

#[test]
fn the_line_is_what_a_reader_posts_and_the_checker_reads() {
    let signature = verdict().sign(&key());
    let line = verdict().line("AgencyRed", &signature).unwrap();
    assert_eq!(line, format!("PASS (AgencyRed) at {HEAD} sig:{signature}"));
    assert_eq!(
        parse_line(&line),
        Some(VerdictLine {
            reader: "AgencyRed".into(),
            head: HEAD.into(),
            signature: signature.clone()
        })
    );
    assert_eq!(verdict().verify_line(&key().public(), &line), Ok(()));
    assert!(verdict().line("Agency Red", &signature).is_err());
}

#[test]
fn a_line_that_is_not_the_whole_form_is_refused() {
    let signature = verdict().sign(&key());
    let good = format!("PASS (AgencyRed) at {HEAD} sig:{signature}");
    let bad = [
        good.replacen("PASS", "pass", 1),
        good.replacen("PASS", "FAIL", 1),
        format!("{good} and more"),
        format!("see {good}"),
        format!("{good}\nPASS"),
        format!("PASS (AgencyRed) at {} sig:{signature}", &HEAD[..8]),
        format!(
            "PASS (AgencyRed) at {} sig:{signature}",
            HEAD.to_uppercase()
        ),
        format!("PASS (Agency Red) at {HEAD} sig:{signature}"),
        format!("PASS () at {HEAD} sig:{signature}"),
        format!("PASS (AgencyRed) at {HEAD} sig:"),
        format!("PASS (AgencyRed) at {HEAD}"),
        format!("PASS (AgencyRed) at {HEAD} sig:{signature} "),
    ];
    for line in bad {
        assert_eq!(parse_line(&line), None, "{line}");
        assert!(
            verdict().verify_line(&key().public(), &line).is_err(),
            "{line}"
        );
    }
}

#[test]
fn a_line_names_the_head_that_is_checked_and_its_reason_does_not_repeat_it() {
    let signature = verdict().sign(&key());
    let line = verdict().line("AgencyRed", &signature).unwrap();
    let other = Verdict {
        head: "a".repeat(40),
        ..verdict()
    };
    let why = other.verify_line(&key().public(), &line).unwrap_err();
    assert!(why.contains("another head"), "{why}");
    assert!(!why.contains(&signature), "{why}");
    let wrong_key = AccountKey::from_seed([9; 32]).public();
    let why = verdict().verify_line(&wrong_key, &line).unwrap_err();
    assert!(!why.contains(&signature), "{why}");
}

#[test]
fn a_readers_name_may_hold_hyphens_and_underscores() {
    let signature = verdict().sign(&key());
    for reader in ["red-1", "red_1"] {
        let line = verdict().line(reader, &signature).unwrap();
        let read = parse_line(&line).map(|line| line.reader);
        assert_eq!(read, Some(reader.to_owned()));
    }
}
