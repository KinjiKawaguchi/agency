//! The words of the notices that tell of a version of an org: of one that an agent's unit key signed and the root's node
//! took (`push_units`), and of one that is held for the owner (`pending_root`). Both are written from the difference, hold
//! no more than a push carries, name first what weighs most, and withhold the same (`told`).
use crate::change_words::{place_in_a_list, AFTER_THE_LEADING, UNNAMED_RANK};
use agency_proto::history::HistoryChange;
use told::told;
pub(crate) use told::Withheld;

mod told;

/// The most changes a notice names beside those that lead; the rest are counted.
const MOST_NAMED: usize = 3;
/// The most octets of a notice's words, but for how many more changes there are: what every push carries beside its title
/// and the facts it is opened with. What leads comes first, so it is what a notice of more than that keeps.
const MOST_OCTETS: usize = 750;

/// What a notice says of each change, with its place. Several changes of one plan or one KPI are said in the same words:
/// once, at the first place any of them has. Nothing says what a change without fields weighs: it leads as it stands.
fn placed(changes: &[String], details: &[HistoryChange]) -> Vec<(u8, String)> {
    let mut found: Vec<(u8, String)> = vec![];
    for (index, words) in changes.iter().enumerate() {
        let (place, said) = match details.get(index) {
            Some(fields) => (place_in_a_list(words, fields), told(words, fields)),
            None => (UNNAMED_RANK, words.clone()),
        };
        match found.iter_mut().find(|(_, one)| *one == said) {
            Some((first, _)) => *first = place.min(*first),
            None => found.push((place, said)),
        }
    }
    found
}

/// The words of a notice: `opening`, then each change that leads ("What the owner is told") by name and the first of the
/// rest, as far as `MOST_OCTETS` holds them, and how many more there are. `details` are the changes as fields, in the
/// order of the words; `None` where there are none, and each change is named then as far as they fit.
pub(crate) fn noticed(
    opening: &str,
    changes: &[String],
    details: Option<&[HistoryChange]>,
) -> String {
    let (mut led, rest): (Vec<_>, Vec<_>) = placed(changes, details.unwrap_or_default())
        .into_iter()
        .partition(|(place, _)| *place < AFTER_THE_LEADING);
    let count = led.len() + rest.len();
    led.sort_by_key(|(place, _)| *place);
    let ordered = led.into_iter().chain(rest.into_iter().take(MOST_NAMED));
    let mut words = opening.to_owned();
    let mut named = 0;
    for (_, one) in ordered {
        let joint = if named == 0 { "" } else { "; " };
        if named > 0 && words.len() + joint.len() + one.len() > MOST_OCTETS {
            break;
        }
        words.push_str(joint);
        words.push_str(&one);
        named += 1;
    }
    let mut words = cut(words);
    let counted = count - named;
    if counted > 0 {
        words.push_str(&format!("; and {counted} more"));
    }
    words
}

/// The end of `words` that says how many more changes there are, as `noticed` writes it. What a change says ends in an id,
/// a number or a name in quotation marks, so no name reads as this.
pub(crate) fn counted_rest(words: &str) -> Option<&str> {
    let rest = &words[words.rfind("; and ")?..];
    let count = rest.strip_prefix("; and ")?.strip_suffix(" more")?;
    let is_count = !count.is_empty() && count.bytes().all(|one| one.is_ascii_digit());
    is_count.then_some(rest)
}

/// `words`, where a first change is longer than a push carries cut at a character.
fn cut(mut words: String) -> String {
    if words.len() > MOST_OCTETS {
        let mut end = MOST_OCTETS - '\u{2026}'.len_utf8();
        while !words.is_char_boundary(end) {
            end -= 1;
        }
        words.truncate(end);
        words.push('\u{2026}');
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_words::UNNAMED_WORDS;
    use agency_proto::history::{ChangeKind, ChangeSubject};

    fn words(items: &[&str]) -> Vec<String> {
        items.iter().map(|one| (*one).to_owned()).collect()
    }

    fn what(changes: &[String], details: &[HistoryChange]) -> String {
        noticed("", changes, Some(details))
    }

    #[test]
    fn how_many_more_there_are_is_read_from_the_end_alone() {
        for (words, rest) in [
            (
                "add seat w1; move seat w2; and 12 more",
                Some("; and 12 more"),
            ),
            ("add seat w1", None),
            ("add seat w1; and more", None),
            ("add seat w1; and some more", None),
            ("add seat w1; and  more", None),
            ("add seat w1 (\"Pat; and 3 more\")", None),
        ] {
            assert_eq!(counted_rest(words), rest, "{words}");
        }
    }

    #[test]
    fn the_first_three_changes_are_named_and_the_rest_counted() {
        let plain = HistoryChange::new(ChangeKind::Changed, ChangeSubject::Department);
        let of = |items: &[&str]| what(&words(items), &vec![plain.clone(); items.len()]);
        assert_eq!(of(&["a", "b", "c"]), "a; b; c");
        assert_eq!(of(&["a", "b", "c", "d"]), "a; b; c; and 1 more");
        assert_eq!(of(&["a", "b", "c", "d", "e", "f"]), "a; b; c; and 3 more");
    }

    /// Nothing says which of them weighs, so none is counted while it fits.
    #[test]
    fn changes_without_fields_are_named_in_their_order_as_far_as_they_fit() {
        let many = words(&["a", "b", "c", "d", "e"]);
        assert_eq!(noticed("", &many, None), "a; b; c; d; e");
        let long: Vec<String> = ["a", "b", "c"].map(|one| one.repeat(300)).to_vec();
        let said = noticed("", &long, None);
        assert_eq!(said, format!("{}; {}; and 1 more", long[0], long[1]));
    }

    #[test]
    fn what_a_notice_opens_with_counts_in_its_bound() {
        let changes: Vec<String> = ["a", "b", "c"].map(|one| one.repeat(246)).to_vec();
        let all = changes.join("; ");
        assert_eq!(noticed("", &changes, None), all);
        assert_eq!(
            noticed(&"o".repeat(8), &changes, None),
            "o".repeat(8) + &all
        );
        assert_eq!(
            noticed(&"o".repeat(9), &changes, None),
            format!(
                "{}{}; {}; and 1 more",
                "o".repeat(9),
                changes[0],
                changes[1]
            )
        );
    }

    #[test]
    fn what_leads_is_named_however_many_other_changes_stand_before_it() {
        let of = |kind, about| HistoryChange::new(kind, about);
        let plain = of(ChangeKind::Changed, ChangeSubject::Department);
        let changes = words(&[
            "a",
            "b",
            "c",
            "d",
            "remove agent x",
            "change the node",
            UNNAMED_WORDS,
        ]);
        let mut details = vec![plain; 4];
        details.push(of(ChangeKind::Removed, ChangeSubject::Agent));
        details.push(of(ChangeKind::Changed, ChangeSubject::Node));
        details.push(of(ChangeKind::Changed, ChangeSubject::Org));
        assert_eq!(
            what(&changes, &details),
            format!("{UNNAMED_WORDS}; change the node; remove agent x; a; b; c; and 1 more")
        );
    }

    #[test]
    fn a_notice_holds_what_a_push_carries_and_counts_the_rest() {
        let removed = HistoryChange::new(ChangeKind::Removed, ChangeSubject::Agent);
        let long = "x".repeat(MOST_OCTETS / 2 - 1);
        let second = format!("y{}", &long[1..]);
        let changes = vec![long.clone(), second.clone(), format!("z{}", &long[1..])];
        let details = vec![removed; 3];
        assert_eq!(
            what(&changes, &details),
            format!("{long}; {second}; and 1 more")
        );
        // Three octets a character, so that the cut falls between two.
        let one = "あ".repeat(MOST_OCTETS);
        let said = what(std::slice::from_ref(&one), &details);
        assert!(
            said.len() <= MOST_OCTETS && said.ends_with('\u{2026}'),
            "{said}"
        );
        assert!(said.trim_end_matches('\u{2026}').chars().all(|c| c == 'あ'));
    }

    #[test]
    fn a_change_too_long_for_a_push_is_cut_at_the_last_character_that_fits() {
        let cut = |one: String| what(std::slice::from_ref(&one), &[]);
        let kept = |count: usize| "あ".repeat(count) + "\u{2026}";
        assert_eq!(cut("あ".repeat(MOST_OCTETS)), kept(249));
        let offset = "a".to_owned() + &"あ".repeat(MOST_OCTETS);
        assert_eq!(cut(offset), "a".to_owned() + &kept(248));
    }
}
