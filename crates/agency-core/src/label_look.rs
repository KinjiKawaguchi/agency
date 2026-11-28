//! How a label looks to the owner who reads a plan before the one signature (agency#863). A label comes from what a
//! team's runtime reports, which agents influence, so the words that show it must not be forgeable, and a person must
//! be told when it is made to be mistaken for another.
use agency_proto::OrgDefinition;

/// `text` as a quoted value, the quote and the backslash escaped, so that no value can end its own quotes and begin a
/// column of the line that shows it. Hidden and control characters are `printable`'s to remove first.
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The Latin letter a Cyrillic, Greek or full-width letter is mistaken for, when it is one.
fn latin_lookalike(c: char) -> Option<char> {
    let letter = match c {
        'Ａ'..='Ｚ' => return char::from_u32(c as u32 - 0xFF21 + 'a' as u32),
        'ａ'..='ｚ' => return char::from_u32(c as u32 - 0xFF41 + 'a' as u32),
        'А' | 'а' | 'Α' | 'α' => 'a',
        'В' | 'Β' => 'b',
        'С' | 'с' => 'c',
        'Е' | 'е' | 'Ε' => 'e',
        'Н' | 'Η' => 'h',
        'І' | 'і' | 'Ι' => 'i',
        'Ј' | 'ј' => 'j',
        'К' | 'к' | 'Κ' => 'k',
        'М' | 'Μ' => 'm',
        'Ν' => 'n',
        'О' | 'о' | 'Ο' | 'ο' => 'o',
        'Р' | 'р' | 'Ρ' => 'p',
        'Ѕ' | 'ѕ' => 's',
        'Т' | 'Τ' => 't',
        'Υ' | 'у' => 'y',
        'Х' | 'х' | 'Χ' => 'x',
        'Ζ' => 'z',
        _ => return None,
    };
    Some(letter)
}

/// A label as it reads when the letters that look alike are the same: lowercase, with no white space.
fn skeleton(text: &str) -> String {
    // A letter is looked up as it is written, before it is lowercased: an upper-case lookalike (a Greek Η, a Cyrillic
    // В) is in the table and its lower-case form need not be.
    text.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| match latin_lookalike(c) {
            Some(letter) => letter.to_lowercase().collect::<Vec<char>>(),
            None => c.to_lowercase().collect(),
        })
        .collect()
}

/// A word with a plain Latin letter next to a letter of another script that looks like one.
fn mixes_scripts(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        word.chars().any(|c| c.is_ascii_alphabetic())
            && word.chars().any(|c| latin_lookalike(c).is_some())
    })
}

/// The shortest label of a member that is looked for inside another: a shorter one is in too many labels to mean it.
const MOST_SHORT: usize = 3;

/// What may be wrong with the look of the label `label` an agent would take in `body`: that it reads as a member's,
/// a seat's or an external party's label (the same but for a lookalike letter, or holding it), or that it mixes
/// scripts. A warning, never a refusal: an equal label is refused elsewhere, and the owner decides the rest.
pub fn warnings(body: &OrgDefinition, label: &str) -> Vec<String> {
    let own = skeleton(label);
    let people = body
        .people
        .iter()
        .filter(|one| one.kind.is_none())
        .map(|one| ("member", &one.id, &one.label));
    let seats = body.seats.iter().map(|one| ("seat", &one.id, &one.label));
    let externals = body
        .externals
        .iter()
        .map(|one| ("external party", &one.id, &one.label));
    let mut found: Vec<String> = vec![];
    for (what, id, theirs) in people.chain(seats).chain(externals) {
        let seen = skeleton(theirs);
        if seen.chars().count() < MOST_SHORT {
            continue;
        }
        if own == seen && label != theirs {
            found.push(format!("its label looks like the label of {what} {id}"));
        } else if own != seen && own.contains(&seen) {
            found.push(format!("its label holds the label of {what} {id}"));
        }
    }
    if mixes_scripts(label) {
        found.push(
            "its label mixes Latin letters with letters of another script that look like them"
                .to_owned(),
        );
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
