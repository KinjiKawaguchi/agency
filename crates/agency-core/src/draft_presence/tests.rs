use super::*;

fn acme() -> Id {
    Id::parse("acme").unwrap()
}

fn line(text: &str, custody: Custody) -> (String, Custody) {
    (text.to_owned(), custody)
}

#[test]
fn a_prompt_for_one_change_says_it_whole() {
    let said = words(&acme(), "ab12-cd34-ef56", vec![line("a", Custody::Browser)]);
    assert_eq!(
        said,
        "Sign 1 change for acme (draft code ab12-cd34-ef56): a"
    );
}

#[test]
fn a_prompt_says_the_count_then_what_needs_the_hardware_then_the_others_and_what_it_leaves_out() {
    let lines = vec![
        line("low 1", Custody::Browser),
        line("high 1", Custody::Hardware),
        line("low 2", Custody::Browser),
        line("high 2", Custody::Hardware),
        line("low 3", Custody::Browser),
    ];
    assert_eq!(
        words(&acme(), "c", lines.clone()),
        "Sign 5 changes for acme (draft code c): high 1; high 2; low 1; and 2 more, which the app shows"
    );
    assert_eq!(
        words(&acme(), "c", lines[..3].to_vec()),
        "Sign 3 changes for acme (draft code c): high 1; low 1; low 2"
    );
}

#[test]
fn a_long_change_is_cut_by_characters_and_says_so() {
    let whole = "→".repeat(MOST_LINE_CHARS);
    assert_eq!(cut(&whole), whole);
    assert_eq!(cut(&format!("{whole}x")), format!("{whole}… (cut)"));
}
