use super::*;

#[test]
fn english_words_get_a_space_after_a_word_and_none_after_white_space() {
    assert_eq!(
        spoken_into("Where are", 9, "we on it", Language::English),
        ("Where are we on it".to_owned(), 18)
    );
    assert_eq!(
        spoken_into("Where are ", 10, "we", Language::English),
        ("Where are we".to_owned(), 12)
    );
    assert_eq!(
        spoken_into("Line\n", 5, "next", Language::English),
        ("Line\nnext".to_owned(), 9)
    );
    assert_eq!(
        spoken_into("", 0, "  Hello  ", Language::English),
        ("Hello".to_owned(), 5)
    );
}

#[test]
fn japanese_words_get_no_space() {
    assert_eq!(
        spoken_into("進み具合は", 15, "どうですか", Language::Japanese),
        ("進み具合はどうですか".to_owned(), 30)
    );
}

#[test]
fn the_words_go_in_at_the_cursor_and_the_rest_stays_after_them() {
    assert_eq!(
        spoken_into("Hello there", 5, "you", Language::English),
        ("Hello you there".to_owned(), 9)
    );
    assert_eq!(
        spoken_into("こんにちは", 6, "ああ", Language::Japanese),
        ("こんああにちは".to_owned(), 12)
    );
}

#[test]
fn a_cursor_past_the_end_or_inside_a_character_is_moved_back() {
    assert_eq!(
        spoken_into("Hi", 40, "there", Language::English),
        ("Hi there".to_owned(), 8)
    );
    // Byte 4 is inside the second character: the words go in before it.
    assert_eq!(
        spoken_into("こんにちは", 4, "ああ", Language::Japanese),
        ("こああんにちは".to_owned(), 9)
    );
}

#[test]
fn words_of_only_white_space_add_nothing() {
    assert_eq!(
        spoken_into("Hi", 2, " \n\t", Language::English),
        ("Hi".to_owned(), 2)
    );
}

#[test]
fn an_ended_listening_is_a_problem_only_for_what_stops_it_unasked() {
    for quiet in [0, 5, 7, 8] {
        assert_eq!(problem_of_status(quiet), None, "{quiet}");
    }
    assert_eq!(problem_of_status(1), Some(Problem::Language));
    assert_eq!(problem_of_status(2), Some(Problem::Language));
    assert_eq!(problem_of_status(9), Some(Problem::Network));
    assert_eq!(problem_of_status(10), Some(Problem::NoMicrophone));
    for other in [3, 4, 6, 11, -1] {
        assert_eq!(problem_of_status(other), Some(Problem::Failed), "{other}");
    }
}

#[test]
fn an_error_at_the_start_says_what_to_change_where_the_system_tells_it() {
    assert_eq!(problem_of_error(0x8004_5509_u32 as i32), Problem::OnlineOff);
    assert_eq!(problem_of_error(0x8007_0005_u32 as i32), Problem::Blocked);
    assert_eq!(problem_of_error(0x8000_4005_u32 as i32), Problem::Failed);
}

#[test]
fn an_agreement_is_shared_by_its_clones_and_not_given_at_first() {
    let agreement = Agreement::default();
    let other = agreement.clone();
    assert!(!other.is_given());
    agreement.give();
    assert!(other.is_given());
    assert!(!Agreement::default().is_given());
}

#[test]
fn the_tags_are_the_recognizer_s() {
    assert_eq!(Language::English.tag(), "en-US");
    assert_eq!(Language::Japanese.tag(), "ja-JP");
}

#[cfg(not(windows))]
#[test]
fn a_system_other_than_windows_has_no_recognizer() {
    assert!(system().is_none());
}
