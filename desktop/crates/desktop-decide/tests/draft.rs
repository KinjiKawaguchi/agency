//! Pressing an option of the box: it is picked, and pressed again it is let go of, with the words written kept.
use desktop_decide::Draft;
use proptest::prelude::*;

fn draft(choice: Option<&str>, text: &str) -> Draft {
    Draft {
        choice: choice.map(str::to_owned),
        text: text.to_owned(),
    }
}

#[test]
fn an_option_is_picked_when_none_is_and_moved_when_another_is() {
    assert_eq!(draft(None, "why").after_press("a"), draft(Some("a"), "why"));
    assert_eq!(
        draft(Some("a"), "why").after_press("b"),
        draft(Some("b"), "why")
    );
}

#[test]
fn the_picked_option_is_let_go_of_when_it_is_pressed_again() {
    let picked = draft(None, "why").after_press("a");
    assert_eq!(picked.after_press("a"), draft(None, "why"));
    assert_eq!(
        picked.after_press("a").after_press("a"),
        picked,
        "and it can be picked again"
    );
}

#[test]
fn an_option_whose_key_is_a_prefix_of_the_picked_one_is_another_option() {
    assert_eq!(
        draft(Some("ab"), "").after_press("a").choice.as_deref(),
        Some("a")
    );
    assert_eq!(
        draft(Some("a"), "").after_press("ab").choice.as_deref(),
        Some("ab")
    );
}

proptest! {
    #[test]
    fn a_press_leaves_the_words_and_lets_go_exactly_of_the_picked_option(
        picked in proptest::option::of("[a-c]{0,2}"),
        key in "[a-c]{0,2}",
        text in ".{0,20}",
    ) {
        let before = Draft { choice: picked.clone(), text: text.clone() };
        let after = before.after_press(&key);
        prop_assert_eq!(&after.text, &text);
        if picked.as_deref() == Some(key.as_str()) {
            prop_assert_eq!(after.choice, None);
        } else {
            prop_assert_eq!(after.choice, Some(key));
        }
    }
}
