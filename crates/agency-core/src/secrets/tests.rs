use super::looks_secret;
use serde_json::Value;

/// `testdata/secret-texts.json`: what every implementation of the rule holds, and what none does.
fn cases(kind: &str) -> Vec<(String, String)> {
    let file: Value =
        serde_json::from_str(include_str!("../../../../testdata/secret-texts.json")).unwrap();
    file[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["why"].as_str().unwrap().to_owned(),
                case["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn every_text_the_cases_hold_looks_secret() {
    let held = cases("held");
    assert!(held.len() >= 10);
    for (why, text) in held {
        assert!(looks_secret(&text), "{why}: {text}");
    }
}

#[test]
fn no_text_the_cases_let_through_looks_secret() {
    let through = cases("notHeld");
    assert!(through.len() >= 10);
    for (why, text) in through {
        assert!(!looks_secret(&text), "{why}: {text}");
    }
}

#[test]
fn the_text_without_breaks_has_no_white_space_and_none_of_the_characters_that_show_nothing() {
    let text = "a \t\n\u{a0}\u{3000}\u{ad}\u{34f}\u{180e}\u{200b}\u{200f}\u{202a}\u{202e}\u{2060}\u{2064}\u{2066}\u{2069}\u{feff}b";
    assert_eq!(super::without_breaks(text), "ab");
}

#[test]
fn only_the_escapes_that_are_not_part_of_a_character_stay_as_they_were_written() {
    let decoded = |text| super::unhide::percent_decoded(text, false);
    assert_eq!(decoded("ghp%5F%FFx 100%"), "ghp_%FFx 100%");
    assert_eq!(decoded("%FF%67%68%70%5F"), "%FFghp_");
    assert_eq!(decoded("%C3%67%E6%97"), "%C3g%E6%97");
    assert_eq!(decoded("%e6%97%a5%e6"), "\u{65e5}%e6");
    assert_eq!(decoded("%c3%a9%FF%c3%a9"), "\u{e9}%FF\u{e9}");
    assert_eq!(decoded("ghp%5Fx %e6%97%a5"), "ghp_x \u{65e5}");
    assert_eq!(decoded("%FF%FE"), "%FF%FE");
}

#[test]
fn an_escape_is_read_whole_with_its_end_or_without_it_and_one_in_another_to_three_levels() {
    let unescaped = super::unhide::unescaped;
    assert_eq!(unescaped("a&#95;b&#95c&#x5f;d&#x5Fz"), "a_b_c_d_z");
    assert_eq!(
        unescaped("a\\u{5f}b\\u{1F600}c\\u{}d"),
        "a_b\u{1f600}c\\u{}d"
    );
    assert_eq!(unescaped("a&#37;5Fb\\u00255Fc%26%2395%3Bd"), "a_b_c_d");
    assert_eq!(unescaped("a%2525255F"), "a%5F");
    assert_eq!(unescaped("&#99999999;&#;"), "&#99999999;&#;");
    // A named reference is read with its `&` and `;`, whatever the length of its name.
    assert_eq!(unescaped("a&lt;b&lowbar;c&UnderBar;d&gt"), "a<b_c_d&gt");
}

#[test]
fn an_escape_that_stands_for_no_character_is_kept_in_one_reading_and_taken_out_in_the_other() {
    let text = "a%FFb%C3c\\uD800d\\uDFFFe\\u{110000}f&#xD800;g&#1114112;h";
    assert_eq!(super::unhide::unescaped(text), text);
    assert_eq!(super::unhide::unescaped_dropping(text), "abcdefgh");
    // A high surrogate with no low one after it is six characters long; what follows it is read on.
    assert_eq!(super::unhide::unescaped_dropping("\\uD835\\u0067"), "g");
    assert_eq!(super::unhide::unescaped("\\uD835\\u0067"), "\\uD835g");
    // What is no escape at all stays in both: no digits, too many, a name no reference has.
    for kept in ["\\u{}", "&#99999999;", "&#;", "&nosuch;", "\\u12", "%G0"] {
        assert_eq!(super::unhide::unescaped_dropping(kept), kept, "{kept}");
    }
    assert_eq!(
        super::unhide::unescaped_dropping("%e6%97%a5%e6"),
        "\u{65e5}"
    );
}

#[test]
fn a_control_character_is_one_that_shows_nothing() {
    assert_eq!(
        super::without_breaks("a\u{0}\u{7}\u{1b}\u{1f}\u{7f}\u{85}\u{9f}b"),
        "ab"
    );
    assert_eq!(super::without_breaks("a\u{a0}\u{a1}b"), "a\u{a1}b");
}

/// Each reading of an encoded run on its own: the texts of the cases that are encoded are held by other rules too, so a
/// wrong value of one character, or bits carried wrong from one byte to the next, would pass there unseen.
#[test]
fn an_encoded_run_decodes_to_its_bytes_exactly() {
    use super::encoded::{decoded_base64, holds_encoded_marker};
    assert_eq!(
        decoded_base64(b"QUtJQUlPU0ZPRE5ON0VYQU1QTEU"),
        b"AKIAIOSFODNN7EXAMPLE"
    );
    assert_eq!(decoded_base64(b"4K-AQQ"), [0xe0, 0xaf, 0x80, 0x41]);
    // An AWS key id as hex: its capitals' codes end in digits (`A` is 41), so each digit is read by its value or the
    // capital is read as another character.
    let hex: String = "AKIAIOSFODNN7EXAMPLE"
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert!(holds_encoded_marker(&hex));
}

/// Every character the look-alike table reads as another, by code point, each with what it reads as: the table is
/// read through every character, so that no entry is added or lost without this list naming it.
const LOOKALIKES: &str = "\
    ıi ɑa ɡg ɩi ΑA ΒB ΕE ΖZ ΗH ΙI ΚK ΜM \
    ΝN ΟO ΡP ΤT ΥY ΧX αa γy ιi νv οo ρp \
    υu ЅS ІI ЈJ АA ВB ЕE КK МM НH ОO РP \
    СC ТT ХX аa еe оo рp сc уy хx ѕs іi \
    јj ҮY һh ӏl ԁd ԚQ ԛq ԜW ԝw զq հh ոn \
    սu ցg օo ᎢT ᎪA ᎫJ ᎬE ᎳW ᎷM ᎻH ᏀG ᏃZ \
    ᏙV ᏚS ᏞL ᏟC ᏢP ᏦK ᏴB ạa ‐- ‒- –- —- \
    ⁃- −- ⲟo ⲣp ꓗK ꓮA ꜱs ꞡg";

#[test]
fn the_lookalike_table_holds_these_characters_and_no_other() {
    let read: Vec<(char, char)> = (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter_map(|char| super::lookalikes::latin(char).map(|latin| (char, latin)))
        .collect();
    let listed: Vec<(char, char)> = LOOKALIKES
        .split_whitespace()
        .map(|pair| {
            let mut chars = pair.chars();
            (chars.next().unwrap(), chars.next().unwrap())
        })
        .collect();
    assert_eq!(read, listed);
}

/// Property: a token written in escapes is held whatever escape that stands for no character is put among them, and
/// wherever: a byte that starts no UTF-8 character, a lone surrogate, a point past U+10FFFF, in any of the escape kinds
/// the rule reads. Bounds: four tokens of the shared cases, each in one escape kind; one such escape put in.
mod escapes_of_no_character {
    use proptest::prelude::*;

    const TOKENS: [&str; 4] = [
        "AKIAIOSFODNN7EXAMPLQ",
        "ghp_a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8",
        "xoxb-1234567890-abcdefABCDEF",
        "sk-ant-api03-a1B2c3D4e5F6g7H8i9J0",
    ];

    fn escaped(kind: usize, char: char) -> String {
        let point = u32::from(char);
        match kind {
            0 => format!("%{point:02X}"),
            1 => format!("\\u{point:04x}"),
            _ => format!("&#{point};"),
        }
    }

    fn no_character() -> impl Strategy<Value = String> {
        let point = || prop_oneof![0xd800u32..=0xdfff, 0x11_0000u32..=0xff_ffff];
        prop_oneof![
            (0x80u32..=0xff).prop_map(|byte| format!("%{byte:02X}")),
            (0xd800u32..=0xdfff).prop_map(|unit| format!("\\u{unit:04X}")),
            point().prop_map(|point| format!("\\u{{{point:x}}}")),
            point().prop_map(|point| format!("&#x{point:X};")),
            (1_114_112u32..=9_999_999).prop_map(|point| format!("&#{point};")),
        ]
    }

    proptest! {
        #[test]
        fn a_token_in_escapes_is_held_with_an_escape_of_no_character_anywhere_among_them(
            token in 0..TOKENS.len(),
            kind in 0..3usize,
            none in no_character(),
            at in 0..=40usize,
        ) {
            let escapes: Vec<String> = TOKENS[token].chars().map(|char| escaped(kind, char)).collect();
            let at = at.min(escapes.len());
            let text = [&escapes[..at], std::slice::from_ref(&none), &escapes[at..]].concat().concat();
            prop_assert!(super::super::looks_secret(&text), "{text}");
        }
    }
}
