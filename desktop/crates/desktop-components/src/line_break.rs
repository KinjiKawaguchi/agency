//! Where a line of text may end: GPUI's rule for a break, with the Japanese rules for the marks that may not start or end a line (JIS X 4051).
//!
//! GPUI breaks before any character that is not part of a Latin word, so a long Japanese sentence breaks wherever the width runs out, and a line can start with
//! "。" or end with "「". This is the one place that decides the breaks instead: the same candidates GPUI has, without the ones the rules forbid. A text that
//! holds none of the marks is broken exactly as GPUI breaks it (`wraps_like_gpui` of the tests holds that against GPUI's own wrapper).

use std::ops::Range;

/// The characters no line may start with: closing marks, the marks that stand at the end of a clause, the prolonged sound mark, the iteration marks, the small kana and the leaders.
const NOT_AT_LINE_START: &str = "、。，．）］｝〕〉》」』】〙〗〟’”»・：；？！‼⁇⁈⁉ーゝゞヽヾ々〻ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ‥…ｰ)]}";

/// The characters no line may end with: opening marks.
const NOT_AT_LINE_END: &str = "（［｛〔〈《「『【〘〖〝‘“«([{";

/// Whether a text holds a mark the rules are about. A text without one is wrapped by GPUI itself.
pub fn has_marks(text: &str) -> bool {
    text.chars().any(|character| {
        NOT_AT_LINE_START.contains(character) || NOT_AT_LINE_END.contains(character)
    })
}

/// Whether a line may break between `before` and `after`.
pub fn may_break_between(before: char, after: char) -> bool {
    !NOT_AT_LINE_START.contains(after) && !NOT_AT_LINE_END.contains(before)
}

/// GPUI's `is_word_char`: a character that does not start a break of its own.
fn is_word_character(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, '\u{00C0}'..='\u{00FF}' | '\u{0100}'..='\u{017F}' | '\u{0180}'..='\u{024F}' | '\u{0400}'..='\u{04FF}')
        || matches!(
            character,
            '-' | '_' | '.' | '\'' | '$' | '%' | '@' | '#' | '^' | '~' | ',' | '=' | ':' | '⋯'
        )
}

/// A place where a line may break, and how wide the line was up to it.
#[derive(Clone, Copy)]
struct Candidate {
    at: usize,
    width_before: f32,
}

/// The byte offsets at which the lines after the first begin, for one paragraph (a text without a line feed), wrapped to `width`.
/// `advance` is the width of one character, as GPUI measures it.
///
/// A line breaks at the last place before it overflowed that the rules allow, so a mark that would have started a line brings the character before it down
/// (or, if that is a mark too, the characters before it). A line with no such place is not broken before a mark that may not start a line: it runs over by it.
pub fn breaks(paragraph: &str, width: f32, mut advance: impl FnMut(char) -> f32) -> Vec<usize> {
    let mut found = Vec::new();
    let mut line_start = 0;
    let mut line_width = 0.0_f32;
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut has_started = false;
    let mut before = '\0';
    for (at, character) in paragraph.char_indices() {
        if is_word_character(character) {
            if before == ' ' && character != ' ' && has_started {
                candidates.push(Candidate {
                    at,
                    width_before: line_width,
                });
            }
        } else if character != ' ' && has_started {
            candidates.push(Candidate {
                at,
                width_before: line_width,
            });
        }
        if character != ' ' && !has_started {
            has_started = true;
        }
        let character_width = advance(character);
        line_width += character_width;
        if line_width > width && at > line_start {
            let allowed = candidates.iter().rposition(|candidate| {
                candidate.at > line_start
                    && may_break_between(
                        char_before(paragraph, candidate.at),
                        char_at(paragraph, candidate.at),
                    )
            });
            match allowed {
                Some(index) => {
                    let chosen = candidates[index];
                    found.push(chosen.at);
                    line_start = chosen.at;
                    line_width -= chosen.width_before;
                    candidates.drain(..=index);
                    for candidate in &mut candidates {
                        candidate.width_before -= chosen.width_before;
                    }
                }
                None if may_break_between(before, character) => {
                    found.push(at);
                    line_start = at;
                    line_width = character_width;
                    candidates.clear();
                }
                None => {}
            }
        }
        before = character;
    }
    found
}

fn char_at(text: &str, at: usize) -> char {
    text[at..].chars().next().unwrap_or('\0')
}

fn char_before(text: &str, at: usize) -> char {
    text[..at].chars().next_back().unwrap_or('\0')
}

/// The lines of a text wrapped to `width`: a line feed ends a line, and a paragraph is wrapped by `breaks`. The ranges cover the text, the line feeds excluded.
pub fn lines(text: &str, width: f32, mut advance: impl FnMut(char) -> f32) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut paragraph_start = 0;
    for paragraph in text.split('\n') {
        let mut start = 0;
        for end in breaks(paragraph, width, &mut advance) {
            found.push(paragraph_start + start..paragraph_start + end);
            start = end;
        }
        found.push(paragraph_start + start..paragraph_start + paragraph.len());
        paragraph_start += paragraph.len() + 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(_: char) -> f32 {
        1.0
    }

    fn text_of(text: &str, width: f32) -> Vec<&str> {
        lines(text, width, fixed)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn a_closing_mark_does_not_start_a_line_and_brings_the_character_before_it_down() {
        // Four characters fit: GPUI would end the first line after え and start the second with 。
        assert_eq!(text_of("あいうえ。おか", 4.0), ["あいう", "え。おか"]);
    }

    #[test]
    fn two_marks_in_a_row_bring_the_character_before_both_down() {
        assert_eq!(text_of("あいう」。えお", 4.0), ["あい", "う」。え", "お"]);
    }

    #[test]
    fn an_opening_mark_does_not_end_a_line() {
        assert_eq!(text_of("あいう「えお」", 4.0), ["あいう", "「えお」"]);
    }

    #[test]
    fn a_small_kana_and_the_prolonged_sound_mark_do_not_start_a_line() {
        assert_eq!(text_of("あいうえっお", 4.0), ["あいう", "えっお"]);
        assert_eq!(text_of("あいうえーお", 4.0), ["あいう", "えーお"]);
        assert_eq!(
            text_of("あいうっえお", 4.0),
            ["あいうっ", "えお"],
            "a small kana may end a line"
        );
    }

    #[test]
    fn a_line_with_no_place_to_break_runs_over_by_the_mark_instead_of_starting_with_it() {
        assert_eq!(text_of("abcdefgh。", 4.0), ["abcd", "efgh。"]);
    }

    #[test]
    fn a_text_without_marks_breaks_where_it_runs_out_of_width() {
        assert_eq!(
            text_of("あいうえおかきく", 3.0),
            ["あいう", "えおか", "きく"]
        );
        assert_eq!(
            text_of("one two three four", 9.0),
            ["one two ", "three ", "four"]
        );
    }

    #[test]
    fn a_line_feed_ends_a_line_and_the_next_paragraph_starts_fresh() {
        assert_eq!(text_of("あい\nうえおか。", 3.0), ["あい", "うえお", "か。"]);
    }

    /// A small deterministic generator: the same texts on every run, so that a failure is made again.
    struct Sequence(u64);

    impl Sequence {
        fn below(&mut self, limit: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) as usize) % limit
        }
    }

    const BASES: &[char] = &[
        'あ', 'い', 'う', 'え', 'お', '日', '本', '語', 'ア', 'カ', 'ン', '字',
    ];
    const CLOSERS: &[char] = &['。', '、', '」', '）', 'っ', 'ー', '！', '…'];
    const OPENERS: &[char] = &['「', '（', '『'];

    /// Japanese text made of tokens a line can always break between: a character, with closing marks after it or an opening mark before it.
    fn japanese_text(sequence: &mut Sequence) -> String {
        let mut text = String::new();
        for _ in 0..sequence.below(60) + 1 {
            if sequence.below(5) == 0 {
                text.push(OPENERS[sequence.below(OPENERS.len())]);
            }
            text.push(BASES[sequence.below(BASES.len())]);
            for _ in 0..[0, 0, 0, 1, 2][sequence.below(5)] {
                text.push(CLOSERS[sequence.below(CLOSERS.len())]);
            }
        }
        text
    }

    #[test]
    fn whatever_the_text_and_the_width_no_line_starts_with_a_closing_mark_or_ends_with_an_opening_one()
     {
        let mut sequence = Sequence(7);
        for _ in 0..2000 {
            let text = japanese_text(&mut sequence);
            let width = (sequence.below(20) + 5) as f32;
            let found = lines(&text, width, fixed);
            let joined: String = found.iter().map(|range| &text[range.clone()]).collect();
            assert_eq!(joined, text, "the lines are the text");
            for range in &found {
                let line = &text[range.clone()];
                let first = line.chars().next().expect("a line is not empty");
                let last = line.chars().next_back().expect("a line is not empty");
                assert!(
                    !NOT_AT_LINE_START.contains(first) || range.start == 0,
                    "{line:?} starts with {first} in {text:?} at width {width}"
                );
                assert!(
                    !NOT_AT_LINE_END.contains(last) || range.end == text.len(),
                    "{line:?} ends with {last} in {text:?} at width {width}"
                );
                assert!(
                    line.chars().count() as f32 <= width,
                    "{line:?} is wider than {width} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn a_text_without_the_marks_is_broken_where_the_width_runs_out() {
        let mut sequence = Sequence(11);
        for _ in 0..500 {
            let text: String = (0..sequence.below(80) + 1)
                .map(|_| BASES[sequence.below(BASES.len())])
                .collect();
            let width = sequence.below(15) + 1;
            let expected: Vec<String> = text
                .chars()
                .collect::<Vec<_>>()
                .chunks(width)
                .map(|chunk| chunk.iter().collect())
                .collect();
            let found: Vec<&str> = lines(&text, width as f32, fixed)
                .into_iter()
                .map(|range| &text[range])
                .collect();
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn the_ranges_cover_the_text_once() {
        let text = "あいう。\nえお「かき」くけ、こ";
        let lines = lines(text, 3.0, fixed);
        let joined: String = lines
            .iter()
            .map(|range| &text[range.clone()])
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(joined, text.replace('\n', ""));
    }
}
