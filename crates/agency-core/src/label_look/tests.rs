use super::*;
use agency_proto::org::{Person, Root};
use agency_proto::org_units::MemberKind;
use agency_proto::seat::{External, Seat};
use agency_proto::{AccountKey, Id};
use std::collections::BTreeMap;

#[test]
fn a_value_is_quoted_with_the_quote_and_the_backslash_escaped() {
    assert_eq!(quoted("plain"), "\"plain\"");
    assert_eq!(quoted("a\"b"), "\"a\\\"b\"");
    assert_eq!(quoted("a\\b"), "\"a\\\\b\"");
    assert_eq!(quoted(""), "\"\"");
}

#[test]
fn letters_that_look_alike_read_the_same_and_case_and_spaces_do_not_matter() {
    assert_eq!(skeleton("Аlice  Smith"), skeleton("alice smith"));
    assert_eq!(skeleton("ＡＢＣ"), "abc");
    // Upper-case lookalikes: a Greek Eta and Nu, a Cyrillic Ve, En, Te and Ka, each for its Latin capital.
    assert_eq!(skeleton("Ηelen"), skeleton("Helen"));
    assert_eq!(skeleton("Νina"), skeleton("Nina"));
    assert_eq!(skeleton("ВНТК"), skeleton("BHTK"));
    assert_ne!(skeleton("alice"), skeleton("alise"));
}

#[test]
fn a_word_that_mixes_a_latin_letter_with_a_lookalike_is_found_and_a_plain_or_wholly_other_one_is_not(
) {
    assert!(mixes_scripts("Plаnner"));
    assert!(!mixes_scripts("Planner"));
    assert!(
        !mixes_scripts("Привет"),
        "a whole word of one script is its own"
    );
    assert!(!mixes_scripts("プランナー"));
}

/// Every character the table takes for a Latin letter, with the letter it gives. The full-width letters are a range
/// of the table, checked apart.
const LOOKALIKES: &[(char, char)] = &[
    ('А', 'a'),
    ('а', 'a'),
    ('Α', 'a'),
    ('α', 'a'),
    ('В', 'b'),
    ('Β', 'b'),
    ('С', 'c'),
    ('с', 'c'),
    ('Е', 'e'),
    ('е', 'e'),
    ('Ε', 'e'),
    ('Н', 'h'),
    ('Η', 'h'),
    ('І', 'i'),
    ('і', 'i'),
    ('Ι', 'i'),
    ('Ј', 'j'),
    ('ј', 'j'),
    ('К', 'k'),
    ('к', 'k'),
    ('Κ', 'k'),
    ('М', 'm'),
    ('Μ', 'm'),
    ('Ν', 'n'),
    ('О', 'o'),
    ('о', 'o'),
    ('Ο', 'o'),
    ('ο', 'o'),
    ('Р', 'p'),
    ('р', 'p'),
    ('Ρ', 'p'),
    ('Ѕ', 's'),
    ('ѕ', 's'),
    ('Т', 't'),
    ('Τ', 't'),
    ('Υ', 'y'),
    ('у', 'y'),
    ('Х', 'x'),
    ('х', 'x'),
    ('Χ', 'x'),
    ('Ζ', 'z'),
];

#[test]
fn every_character_of_the_table_is_taken_for_its_letter() {
    for (lookalike, letter) in LOOKALIKES {
        assert_eq!(
            latin_lookalike(*lookalike),
            Some(*letter),
            "U+{:04X} must be taken for {letter}",
            *lookalike as u32
        );
    }
}

#[test]
fn every_full_width_letter_is_taken_for_its_plain_lower_case_letter() {
    for offset in 0..26u32 {
        let plain = char::from_u32('a' as u32 + offset).unwrap();
        let upper = char::from_u32(0xFF21 + offset).unwrap();
        let lower = char::from_u32(0xFF41 + offset).unwrap();
        assert_eq!(latin_lookalike(upper), Some(plain), "full-width {upper}");
        assert_eq!(latin_lookalike(lower), Some(plain), "full-width {lower}");
    }
}

/// The table is read by asking it about every character there is, so an entry added without a case above, or a case
/// kept for an entry that was taken out, is found here and not by someone remembering to update a copy.
#[test]
fn the_cases_are_the_table_and_nothing_else() {
    let in_the_table: BTreeMap<char, char> = (0..=char::MAX as u32)
        .filter_map(char::from_u32)
        .filter_map(|c| latin_lookalike(c).map(|letter| (c, letter)))
        .collect();
    let full_width = (0..26u32).flat_map(|offset| {
        let plain = char::from_u32('a' as u32 + offset).unwrap();
        [0xFF21, 0xFF41].map(|first| (char::from_u32(first + offset).unwrap(), plain))
    });
    let cases: BTreeMap<char, char> = LOOKALIKES.iter().copied().chain(full_width).collect();
    assert_eq!(in_the_table, cases);
    assert!(
        cases.keys().all(|c| !c.is_ascii()),
        "a plain letter is not a lookalike of itself"
    );
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn member(raw: &str, label: &str) -> Person {
    let key = AccountKey::from_seed([1; 32]).public();
    Person::new(id(raw), label, id(raw), key)
}

fn org() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let at = "2026-11-24T12:00:00Z".to_owned();
    OrgDefinition::new(id("acme"), "Acme".into(), root, at)
}

fn org_with_member(label: &str) -> OrgDefinition {
    org().with_people(vec![member("bob", label)])
}

fn org_with_seat(label: &str) -> OrgDefinition {
    let mut body = org();
    body.seats = vec![Seat::new(id("sam"), label)];
    body
}

fn org_with_external(label: &str) -> OrgDefinition {
    let mut body = org();
    body.externals = vec![External {
        id: id("erin"),
        label: label.into(),
        ask_about: vec![],
        relays: vec![],
        added_by: None,
    }];
    body
}

const LOOKS_LIKE_MEMBER: &str = "its label looks like the label of member bob";
const LOOKS_LIKE_SEAT: &str = "its label looks like the label of seat sam";
const LOOKS_LIKE_EXTERNAL: &str = "its label looks like the label of external party erin";
const HOLDS_MEMBER: &str = "its label holds the label of member bob";
const HOLDS_SEAT: &str = "its label holds the label of seat sam";
const HOLDS_EXTERNAL: &str = "its label holds the label of external party erin";
const MIXES: &str =
    "its label mixes Latin letters with letters of another script that look like them";

// "Асе" is written wholly in Cyrillic letters, so it reads as "Ace" without mixing scripts.
const CYRILLIC_ACE: &str = "Асе";

#[test]
fn a_label_that_reads_as_a_members_is_said_to() {
    assert_eq!(
        warnings(&org_with_member("Ace"), CYRILLIC_ACE),
        [LOOKS_LIKE_MEMBER]
    );
}

#[test]
fn a_label_that_reads_as_a_seats_is_said_to() {
    assert_eq!(
        warnings(&org_with_seat("Ace"), CYRILLIC_ACE),
        [LOOKS_LIKE_SEAT]
    );
}

#[test]
fn a_label_that_reads_as_an_external_partys_is_said_to() {
    let said = warnings(&org_with_external("Ace"), CYRILLIC_ACE);
    assert_eq!(said, [LOOKS_LIKE_EXTERNAL]);
}

#[test]
fn a_label_that_holds_a_members_is_said_to() {
    assert_eq!(
        warnings(&org_with_member("Ace"), "Ace Team"),
        [HOLDS_MEMBER]
    );
}

#[test]
fn a_label_that_holds_a_seats_is_said_to() {
    assert_eq!(warnings(&org_with_seat("Ace"), "Ace Team"), [HOLDS_SEAT]);
}

#[test]
fn a_label_that_holds_an_external_partys_is_said_to() {
    assert_eq!(
        warnings(&org_with_external("Ace"), "Ace Team"),
        [HOLDS_EXTERNAL]
    );
}

#[test]
fn a_label_that_holds_another_through_a_lookalike_is_said_to() {
    let said = warnings(&org_with_member("Ace"), "ＡＣＥ Team");
    assert_eq!(said, [HOLDS_MEMBER]);
}

#[test]
fn a_label_equal_to_another_is_none_of_a_warnings_business() {
    assert!(warnings(&org_with_member("Ace"), "Ace").is_empty());
    assert!(warnings(&org_with_seat("Ace"), "Ace").is_empty());
    assert!(warnings(&org_with_external("Ace"), "Ace").is_empty());
}

#[test]
fn a_label_that_differs_only_in_case_or_spacing_reads_as_the_same() {
    let said = warnings(&org_with_member("Ace Smith"), "aCeSmith");
    assert_eq!(said, [LOOKS_LIKE_MEMBER]);
}

#[test]
fn the_three_kinds_are_looked_through_in_order_members_seats_external_parties() {
    let mut body = org_with_member("Ace");
    body.seats = vec![Seat::new(id("sam"), "Ace")];
    body.externals = org_with_external("Ace").externals;
    assert_eq!(
        warnings(&body, CYRILLIC_ACE),
        [LOOKS_LIKE_MEMBER, LOOKS_LIKE_SEAT, LOOKS_LIKE_EXTERNAL]
    );
}

#[test]
fn an_account_that_is_not_a_person_has_no_label_to_be_taken_for() {
    let mut node = member("bob", "Ace");
    node.kind = Some(MemberKind::Node);
    let body = org().with_people(vec![node]);
    assert!(warnings(&body, CYRILLIC_ACE).is_empty());
    assert!(warnings(&body, "Ace Team").is_empty());
}

#[test]
fn a_label_is_looked_for_from_three_letters_and_not_from_two() {
    assert_eq!(
        warnings(&org_with_member("Abc"), "ＡＢＣ"),
        [LOOKS_LIKE_MEMBER]
    );
    assert_eq!(warnings(&org_with_member("Abc"), "Abcd"), [HOLDS_MEMBER]);
    assert!(warnings(&org_with_member("Ab"), "ＡＢ").is_empty());
    assert!(warnings(&org_with_member("Ab"), "Abcd").is_empty());
}

#[test]
fn the_length_of_a_label_is_counted_in_letters_without_white_space() {
    assert!(warnings(&org_with_member("A b"), "Abx").is_empty());
    assert_eq!(warnings(&org_with_member("A b c"), "Abcx"), [HOLDS_MEMBER]);
    // Two letters written in three bytes each are two letters.
    assert!(warnings(&org_with_member("日本"), "日本人").is_empty());
    assert_eq!(
        warnings(&org_with_member("日本人"), "日本人です"),
        [HOLDS_MEMBER]
    );
}

#[test]
fn a_label_that_mixes_scripts_is_said_to_even_when_it_matches_no_one() {
    assert_eq!(warnings(&org(), "Plаnner"), [MIXES]);
}

#[test]
fn the_mixing_of_scripts_comes_after_the_look_of_another_label() {
    let said = warnings(&org_with_member("Alice"), "Аlice");
    assert_eq!(said, [LOOKS_LIKE_MEMBER, MIXES]);
}

#[test]
fn a_plain_label_that_matches_no_one_gets_no_warning() {
    assert!(warnings(&org(), "Planner").is_empty());
    assert!(warnings(&org_with_member("Alice"), "Planner").is_empty());
    assert!(warnings(&org_with_member("Alice"), "Привет").is_empty());
}

#[test]
fn digits_and_signs_are_part_of_how_a_label_reads() {
    assert_eq!(
        warnings(&org_with_member("Team 1"), "Team1"),
        [LOOKS_LIKE_MEMBER]
    );
    assert!(warnings(&org_with_member("Team 1"), "Team 2").is_empty());
    assert!(warnings(&org_with_member("Team-1"), "Team_1").is_empty());
}
