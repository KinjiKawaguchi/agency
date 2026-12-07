//! The app's Japanese is wrapped by the line rules at every width (agency#3340).
//!
//! The sentences are the string literals of every source of the words, so a sentence added to the app is tested without being listed here.
use desktop_components::line_break::{lines, may_break_between};
use std::path::Path;

/// The double-quoted string literals of a source file, their escapes resolved for `\"` and `\\` only.
fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut characters = source.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '"' {
            continue;
        }
        let mut literal = String::new();
        while let Some(next) = characters.next() {
            match next {
                '\\' => literal.push(characters.next().unwrap_or('\\')),
                '"' => break,
                other => literal.push(other),
            }
        }
        found.push(literal);
    }
    found
}

fn is_japanese(character: char) -> bool {
    matches!(character, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}' | '\u{3000}'..='\u{303F}')
}

/// The width of a character as an em count: a Japanese character is one, anything else half.
fn advance(character: char) -> f32 {
    if is_japanese(character) { 1.0 } else { 0.5 }
}

fn sentences() -> Vec<String> {
    let words = Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop-words/src");
    let mut found: Vec<String> = std::fs::read_dir(words)
        .expect("the words' sources are there")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .flat_map(|path| literals(&std::fs::read_to_string(path).expect("a words source")))
        .filter(|text| text.chars().any(is_japanese) && text.chars().count() >= 8)
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn the_words_sources_are_read_and_hold_sentences_with_the_marks() {
    let found = sentences();
    assert!(found.len() > 30, "{} sentences", found.len());
    assert!(
        found.iter().any(|text| text.contains('。')),
        "a sentence with a full stop"
    );
    assert!(
        found.iter().any(|text| text.contains('「')),
        "a sentence with a bracket"
    );
}

#[test]
fn at_every_width_no_line_of_a_japanese_sentence_starts_with_a_closing_mark_or_ends_with_an_opening_one()
 {
    for text in sentences() {
        for width in 12..80 {
            let found = lines(&text, width as f32, advance);
            let joined: String = found.iter().map(|range| &text[range.clone()]).collect();
            assert_eq!(joined, text.replace('\n', ""), "the lines are the text");
            for pair in found.windows(2) {
                let (before, after) = (&text[pair[0].clone()], &text[pair[1].clone()]);
                let (last, first) = (before.chars().next_back(), after.chars().next());
                if let (Some(last), Some(first)) = (last, first) {
                    assert!(
                        may_break_between(last, first),
                        "{text:?} at width {width}: {before:?} | {after:?}"
                    );
                }
            }
        }
    }
}

/// The app's source files that draw, without the tests.
fn drawing_sources() -> Vec<(String, String)> {
    fn walk(directory: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(directory).expect("the source folder is there") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && !path.to_string_lossy().ends_with("_tests.rs")
                && !path.ends_with("tests.rs")
            {
                found.push((
                    path.to_string_lossy().into_owned(),
                    std::fs::read_to_string(&path).expect("a source file"),
                ));
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.retain(|(path, _)| !path.ends_with("wrapping_tests.rs"));
    found
}

#[test]
fn text_that_wraps_is_drawn_by_prose_and_not_by_gpuis_own_text_elements() {
    for (path, source) in drawing_sources() {
        for element in ["StyledText", "InteractiveText"] {
            assert!(
                !source.contains(element),
                "{path} draws with {element}, which wraps by the width alone: use desktop_components::Prose"
            );
        }
        let lines: Vec<&str> = source.lines().collect();
        for (number, _) in lines.iter().enumerate().filter(|(_, line)| {
            line.contains(".whitespace_normal()") && !line.trim_end().ends_with(';')
        }) {
            let after = lines[number..(number + 4).min(lines.len())].join(" ");
            let draws = ["Prose::new(", "marked(", "linked_text(", "plain_text("]
                .iter()
                .any(|drawer| after.contains(drawer));
            assert!(
                draws,
                "{path}:{} wraps text that does not go through Prose: {after}",
                number + 1
            );
        }
    }
}
