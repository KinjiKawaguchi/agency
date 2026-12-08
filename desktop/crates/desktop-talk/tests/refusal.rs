use desktop_talk::{Refusal, RuntimeReason, refusal_of, refusal_sentence};
use desktop_words::Words;

/// The refusals are the home node's own words, a closed list in `agency-core`. The file is read here, so that a sentence
/// the node adds or changes fails this test until the app has a line for it.
const NODE_WORDS: &str =
    include_str!("../../../../crates/agency-core/src/conversations/refusal.rs");

/// The text of `pub const <name>: &str = "...";` in the node's file (the string may start on the next line).
fn sentence(name: &str) -> String {
    let after = NODE_WORDS
        .split(&format!("pub const {name}: &str ="))
        .nth(1)
        .unwrap_or_else(|| panic!("{name} is not in the node's refusals"));
    let start = after.find('"').unwrap() + 1;
    let end = start + after[start..].find('"').unwrap();
    after[start..end].to_owned()
}

fn reasons() -> Vec<String> {
    let after = NODE_WORDS.split("RUNTIME_REASONS: [&str;").nth(1).unwrap();
    let after = &after[after.find("= [").unwrap() + 3..];
    let list = &after[..after.find(']').unwrap()];
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn each_refusal_of_the_teams_node_is_read_as_what_it_means() {
    for (name, meant) in [
        ("MISPLACED", Refusal::Node),
        ("NOT_FRESH", Refusal::Expired),
        ("TAKES_NONE", Refusal::TakesNone),
        ("CUSTODY", Refusal::Custody),
        ("OWNER_ONLY", Refusal::OwnerOnly),
        ("NO_AGENT", Refusal::NoAgent),
        ("RUNTIME_REFUSED", Refusal::Runtime(None)),
        ("REFUSED_BY_TEAM_NODE", Refusal::Node),
    ] {
        assert_eq!(refusal_of(Some(&sentence(name))), meant, "{name}");
    }
}

#[test]
fn each_reason_a_runtime_gives_is_known_and_three_are_read_as_the_kind_they_are() {
    assert_eq!(
        reasons(),
        [
            "signature",
            "device",
            "custody",
            "owner",
            "definition",
            "expired",
            "malformed"
        ]
    );
    let runtime = sentence("RUNTIME_REFUSED");
    let meant: Vec<_> = reasons()
        .iter()
        .map(|reason| refusal_of(Some(&format!("{runtime}: {reason}"))))
        .collect();
    assert_eq!(
        meant,
        [
            Refusal::Runtime(Some(RuntimeReason::Signature)),
            Refusal::Runtime(Some(RuntimeReason::Device)),
            Refusal::Custody,
            Refusal::OwnerOnly,
            Refusal::Runtime(Some(RuntimeReason::Definition)),
            Refusal::Expired,
            Refusal::Runtime(Some(RuntimeReason::Malformed)),
        ]
    );
}

#[test]
fn what_the_node_said_nothing_of_or_that_is_none_of_its_words_is_the_team_nodes_own() {
    assert_eq!(refusal_of(None), Refusal::Node);
    let runtime = sentence("RUNTIME_REFUSED");
    let long = format!("{}custody", "x".repeat(runtime.len() + 2));
    for said in [
        "",
        "only the owner writes",
        "this device cannot write to agents",
        &format!("{runtime}: "),
        &format!("{runtime}: made up"),
        &format!("{runtime}:signature"),
        &format!("{runtime}: Signature"),
        &long,
        "constructor",
        &format!("{} ", sentence("TAKES_NONE")),
        &"x".repeat(10_000),
    ] {
        assert_eq!(refusal_of(Some(said)), Refusal::Node, "{said:?}");
    }
}

#[test]
fn every_refusal_has_a_sentence_of_its_own_in_each_language_and_none_says_the_nodes_words() {
    let all = [
        Refusal::Custody,
        Refusal::Expired,
        Refusal::TakesNone,
        Refusal::OwnerOnly,
        Refusal::NoAgent,
        Refusal::Runtime(None),
        Refusal::Runtime(Some(RuntimeReason::Signature)),
        Refusal::Runtime(Some(RuntimeReason::Device)),
        Refusal::Runtime(Some(RuntimeReason::Definition)),
        Refusal::Runtime(Some(RuntimeReason::Malformed)),
        Refusal::Node,
    ];
    for words in [Words::English, Words::Japanese] {
        let said: Vec<String> = all
            .iter()
            .map(|refusal| refusal_sentence(*refusal, words))
            .collect();
        for (index, sentence) in said.iter().enumerate() {
            assert!(!sentence.is_empty(), "{:?}", all[index]);
            assert_eq!(
                said.iter().filter(|other| *other == sentence).count(),
                1,
                "{:?} has a sentence of its own",
                all[index]
            );
        }
    }
    assert_eq!(
        refusal_sentence(Refusal::Expired, Words::English),
        Words::English.refusal_expired()
    );
    assert!(
        refusal_sentence(
            Refusal::Runtime(Some(RuntimeReason::Signature)),
            Words::English
        )
        .contains(Words::English.refusal_signature())
    );
}
