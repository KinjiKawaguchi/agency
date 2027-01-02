//! How much of one version an answer of the history lists. A version can change as many things as the org has, and an
//! installed app reads only so many of one version (`MOST_CHANGES`).
use crate::change_words::place_in_a_list;
use agency_proto::history::{ChangeKind, ChangeSubject, HistoryChange, HistoryEntry, MOST_CHANGES};
use agency_proto::Id;

/// `entry` of `org` with at most `MOST_CHANGES` changes: of a version with more, those that weigh most, the weightiest
/// first ("What the owner is told"), and then a line that counts the rest and says where all of them are. Its sentence
/// says the whole of that line: its fields name nothing, so that no reader words it by them.
pub fn within_the_most(org: &Id, entry: HistoryEntry) -> HistoryEntry {
    let HistoryEntry {
        changes,
        change_details: Some(details),
        ..
    } = &entry
    else {
        return entry;
    };
    if changes.len() <= MOST_CHANGES {
        return entry;
    }
    let mut lines: Vec<(&String, &HistoryChange)> = changes.iter().zip(details).collect();
    lines.sort_by_key(|(words, fields)| place_in_a_list(words, fields));
    let listed = &lines[..MOST_CHANGES - 1];
    let left = changes.len() - listed.len();
    let rest = (
        format!(
            "make {left} more changes: `agency audit --org {org}` on the node lists all of them"
        ),
        HistoryChange::new(ChangeKind::Changed, ChangeSubject::Org).with_says_all(false),
    );
    let (changes, details) = listed
        .iter()
        .map(|(words, fields)| ((*words).clone(), (*fields).clone()))
        .chain([rest])
        .unzip();
    HistoryEntry {
        changes,
        change_details: Some(details),
        ..entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn org() -> Id {
        Id::parse("acme").unwrap()
    }

    /// A version with `seats` changes that may be counted, and after them one that leads.
    fn entry(seats: usize) -> HistoryEntry {
        let seat = |n: usize| {
            let fields = HistoryChange::new(ChangeKind::Added, ChangeSubject::Seat);
            (format!("add seat s-{n}"), fields.with_id(format!("s-{n}")))
        };
        let member = HistoryChange::new(ChangeKind::Removed, ChangeSubject::Member);
        let leading = ("remove member bob".to_owned(), member.with_id("bob"));
        let (changes, details): (Vec<String>, Vec<HistoryChange>) =
            (0..seats).map(seat).chain([leading]).unzip();
        let entry =
            json!({ "version": 2, "changes": changes, "changeDetails": details, "isKept": true });
        serde_json::from_value(entry).unwrap()
    }

    #[test]
    fn a_version_with_as_many_changes_as_an_app_takes_stays_as_it_is() {
        let whole = entry(MOST_CHANGES - 1);
        assert_eq!(whole.changes.len(), MOST_CHANGES);
        assert_eq!(within_the_most(&org(), whole.clone()), whole);
    }

    #[test]
    fn a_version_with_more_lists_the_weightiest_first_and_counts_the_rest() {
        let cut = within_the_most(&org(), entry(MOST_CHANGES));
        let details = cut.change_details.as_ref().unwrap();
        assert_eq!(
            (cut.changes.len(), details.len()),
            (MOST_CHANGES, MOST_CHANGES)
        );
        assert_eq!(cut.changes[0], "remove member bob", "it was the last");
        assert_eq!(
            cut.changes[1], "add seat s-0",
            "the others keep their order"
        );
        for (words, fields) in cut.changes.iter().zip(details).take(MOST_CHANGES - 1) {
            let id = fields.id.as_ref().unwrap();
            assert!(words.ends_with(id.as_str()), "{words}: {id}");
        }
        assert_eq!(
            cut.changes[MOST_CHANGES - 1],
            "make 2 more changes: `agency audit --org acme` on the node lists all of them"
        );
        assert_eq!(
            serde_json::to_value(&details[MOST_CHANGES - 1]).unwrap(),
            json!({ "kind": "changed", "about": "org", "saysAll": false }),
            "no name and no id, by which an app would word it"
        );
    }

    /// The Android app refuses a page with a version that lists more. An installed app keeps its bound, so the two are
    /// one number for good.
    #[test]
    fn the_bound_is_the_one_the_android_app_reads_by() {
        let reader = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../android/client/src/main/kotlin/agency/android/client/organization/history/HistoryReader.kt"
        );
        let source = std::fs::read_to_string(reader).unwrap();
        let line = format!("internal const val MOST_CHANGES = {MOST_CHANGES}");
        assert!(source.lines().any(|one| one == line), "{line}");
        assert_eq!(MOST_CHANGES, 200, "what the installed apps take");
    }
}
