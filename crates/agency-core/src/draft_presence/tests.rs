use super::*;

fn acme() -> Id {
    Id::parse("acme").unwrap()
}

#[test]
fn a_prompt_for_one_change_says_it_whole() {
    let said = words(&acme(), "ab12-cd34-ef56", 1, &["a".into()]);
    assert_eq!(
        said,
        "Sign 1 change for acme (draft code ab12-cd34-ef56): a"
    );
}

#[test]
fn a_prompt_counts_changes_and_says_how_many_descriptions_are_left_out() {
    let lines = ["a", "b", "c", "d", "e"].map(str::to_owned);
    assert_eq!(
        words(&acme(), "c", 2, &lines),
        "Sign 2 changes for acme (draft code c): a; b; c; and 2 more, which the app shows"
    );
    assert_eq!(
        words(&acme(), "c", 3, &lines[..3]),
        "Sign 3 changes for acme (draft code c): a; b; c"
    );
}

#[test]
fn a_long_change_is_cut_by_characters_and_says_so() {
    let whole = "→".repeat(MOST_LINE_CHARS);
    assert_eq!(cut(&whole), whole);
    assert_eq!(cut(&format!("{whole}x")), format!("{whole}… (cut)"));
}
