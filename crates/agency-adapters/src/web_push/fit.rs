//! A message that fits the one length every Web Push message is padded to (`ece::PADDED_MESSAGE`). A message that
//! would not fit is shortened, never sent longer: its texts are cut shorter, and at last left out, which the worker
//! shows as it shows a notice of a node that hides titles. How many more changes there are stays at the end of a shorter body.
use serde_json::Value;

/// The keys of a message that hold text the worker shows; the others are the facts it opens the notice with.
const TEXT_KEYS: [&str; 4] = ["label", "detail", "title", "body"];
/// How many characters each text is cut to, in turn, before the texts are left out.
const SHORTER: [usize; 6] = [600, 400, 200, 100, 50, 20];

/// `text` in at most `chars` characters, ending with `…` when it was cut, and with `rest` after it when `text` has it.
fn cut_to(text: &str, chars: usize, rest: Option<&str>) -> String {
    if text.chars().count() <= chars {
        return text.to_owned();
    }
    let rest = rest.filter(|rest| text.contains(rest)).unwrap_or_default();
    let most = chars.saturating_sub(1 + rest.chars().count());
    let kept: String = text.chars().take(most).collect();
    format!("{kept}\u{2026}{rest}")
}

/// The message with each text cut to `chars` characters, or with no text at all for `None`.
fn with_texts(message: &Value, chars: Option<usize>, rest: Option<&str>) -> Value {
    let Some(all) = message.as_object() else {
        return message.clone();
    };
    let kept = all.iter().filter_map(|(key, value)| {
        let is_text = TEXT_KEYS.contains(&key.as_str());
        match (is_text, chars, value.as_str()) {
            (false, _, _) => Some((key.clone(), value.clone())),
            (true, None, _) => None,
            (true, Some(chars), Some(text)) => {
                Some((key.clone(), Value::String(cut_to(text, chars, rest))))
            }
            (true, Some(_), None) => Some((key.clone(), value.clone())),
        }
    });
    Value::Object(kept.collect())
}

/// The message as it is sent, in at most `room` octets: whole when it fits, else with its texts shorter, else without
/// them. `rest` is what its body says of the changes it does not name, which a shorter body keeps. `None` when even the
/// facts alone do not fit.
pub(crate) fn fitted(message: &Value, rest: Option<&str>, room: usize) -> Option<String> {
    std::iter::once(message.clone())
        .chain(
            SHORTER
                .iter()
                .map(|chars| with_texts(message, Some(*chars), rest)),
        )
        .chain(std::iter::once(with_texts(message, None, rest)))
        .map(|one| one.to_string())
        .find(|text| text.len() <= room)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_message_that_fits_is_sent_whole() {
        let message = json!({ "agency": { "type": "device" }, "badge": 1, "detail": "Pixel" });
        let text = message.to_string();
        assert_eq!(fitted(&message, None, text.len()), Some(text));
    }

    #[test]
    fn a_message_that_does_not_fit_has_its_texts_cut_and_then_left_out() {
        let message = json!({
            "agency": { "org": "acme", "team": "app", "request": "r-1" },
            "badge": 2, "label": "l".repeat(200), "detail": "d".repeat(200)
        });
        let whole = message.to_string();
        let room = whole.len() - 1;
        let shorter = fitted(&message, None, room).unwrap();
        let read: Value = serde_json::from_str(&shorter).unwrap();
        assert_eq!(
            read["label"],
            json!(format!("{}\u{2026}", "l".repeat(99))),
            "{shorter}"
        );
        assert_eq!(read["detail"], json!(format!("{}\u{2026}", "d".repeat(99))));
        assert_eq!(read["agency"], message["agency"], "the facts are kept");
        assert_eq!(read["badge"], json!(2));

        let facts = json!({ "agency": message["agency"], "badge": 2 }).to_string();
        let bare = fitted(&message, None, facts.len()).unwrap();
        assert_eq!(bare, facts, "no text fits: the texts are left out");
        assert_eq!(
            fitted(&message, None, facts.len() - 1),
            None,
            "facts that do not fit are never sent longer"
        );
    }

    #[test]
    fn each_step_is_taken_only_when_the_one_before_does_not_fit() {
        let message = json!({ "badge": 0, "title": "t".repeat(60), "body": "b".repeat(30) });
        let at = |chars: Option<usize>| with_texts(&message, chars, None).to_string();
        assert_eq!(
            fitted(&message, None, at(Some(50)).len()),
            Some(at(Some(50)))
        );
        assert_eq!(
            fitted(&message, None, at(Some(20)).len()),
            Some(at(Some(20)))
        );
        let read: Value = serde_json::from_str(&at(Some(20))).unwrap();
        assert_eq!(read["title"].as_str().unwrap().chars().count(), 20);
        assert_eq!(read["body"].as_str().unwrap().chars().count(), 20);
        assert_eq!(
            with_texts(&message, Some(50), None)["body"],
            json!("b".repeat(30)),
            "a text that is short enough is kept whole"
        );
    }

    #[test]
    fn a_text_is_cut_to_its_characters_with_an_ellipsis() {
        assert_eq!(cut_to("abcdef", 6, None), "abcdef");
        assert_eq!(cut_to("abcdefg", 6, None), "abcde\u{2026}");
        assert_eq!(cut_to("日本語のテキスト", 4, None), "日本語\u{2026}");
    }

    #[test]
    fn a_shorter_body_still_says_how_many_more_there_are_and_no_other_text_does() {
        let body = format!("{}; and 7 more. Look.", "b".repeat(300));
        let title = "t".repeat(300);
        let message = json!({ "badge": 0, "title": title, "body": body });
        let room = message.to_string().len() - 1;
        let shorter = fitted(&message, Some("; and 7 more"), room).unwrap();
        let read: Value = serde_json::from_str(&shorter).unwrap();
        assert_eq!(
            read["body"],
            json!(format!("{}\u{2026}; and 7 more", "b".repeat(187)))
        );
        assert_eq!(read["title"], json!(format!("{}\u{2026}", "t".repeat(199))));
        assert_eq!(
            cut_to("abcdefg", 6, Some("; and 7 more")),
            "abcde\u{2026}",
            "a text that does not say it gets no count"
        );
    }
}
