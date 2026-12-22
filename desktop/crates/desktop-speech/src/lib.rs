//! Speech into a field: what a recognizer hears, put into the words already written. The recognizer is the system's:
//! Windows' speech recognition, whose dictation sends the audio to Microsoft's online recognition, so the person agrees
//! to that before it first listens. Linux has no recognizer of the system's, and this crate gives none there: the app
//! draws no microphone, and no speech leaves the machine for a service the person did not choose.
//!
//! Nothing here sends, signs or reads a command: what is heard is text for a field, and the field's owner sends it.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[cfg(windows)]
mod windows;

/// The languages the person can speak in, as on the web and the Apple apps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    English,
    Japanese,
}

impl Language {
    /// The language's BCP 47 tag, as the recognizer takes it.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::English => "en-US",
            Self::Japanese => "ja-JP",
        }
    }
}

/// Why listening did not start or stopped before it was asked to. Each is said in the app's words, after which typing
/// goes on as it was.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Problem {
    /// The system has no microphone, or none it can use.
    NoMicrophone,
    /// The system does not let the app use the microphone.
    Blocked,
    /// The person has not turned on the system's online speech recognition, which the dictation needs.
    OnlineOff,
    /// The recognition needs the network, and it did not answer.
    Network,
    /// The system cannot recognize the language here.
    Language,
    /// Anything else.
    Failed,
}

/// What a recognizer tells while it listens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Heard {
    /// Words the recognizer finished: they go into the field.
    Finished(String),
    /// What the recognizer still guesses at: shown apart from the field, never in it and never sent.
    Guess(String),
    /// The listening ended: asked to, by a pause long enough, or by a problem.
    Ended(Option<Problem>),
}

/// Where a listening tells what it hears. It may be called on any thread.
pub type Sink = Arc<dyn Fn(Heard) + Send + Sync>;

/// One listening, from its start until it ended. Dropping it aborts it.
pub trait Session: Send {
    /// Stops listening: the words being said may still be finished and told, then `Heard::Ended`.
    fn stop(&mut self);
}

/// A system's speech recognition.
pub trait Recognizer: Send + Sync {
    /// Starts listening in `language`; what is heard goes to `sink`. The call does not wait for the microphone.
    fn listen(&self, language: Language, sink: Sink) -> Box<dyn Session>;
    /// Whether the recognizer sends the audio away from the machine, so that the person must agree before it listens.
    fn sends_audio_away(&self) -> bool;
}

/// The system's recognizer: Windows' speech recognition on Windows, and none on any other system.
pub fn system() -> Option<Arc<dyn Recognizer>> {
    #[cfg(windows)]
    return Some(Arc::new(windows::Dictation));
    #[cfg(not(windows))]
    None
}

/// Whether the person agreed, in this run of the app, that the recognizer sends what they say away. It is kept in
/// memory only and asked again after the app starts again. Clones share the answer.
#[derive(Clone, Debug, Default)]
pub struct Agreement(Arc<AtomicBool>);

impl Agreement {
    pub fn is_given(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub fn give(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// What goes into a field after `before` for the words `spoken`: the recognizer gives the words of a pause without the
/// space between them, so English gets one where `before` does not end with white space, and Japanese none. Words of
/// only white space put in nothing.
pub fn spoken_after(before: &str, spoken: &str, language: Language) -> String {
    let words = spoken.trim();
    if words.is_empty() {
        return String::new();
    }
    let needs_gap = language == Language::English
        && before
            .chars()
            .next_back()
            .is_some_and(|last| !last.is_whitespace());
    let gap = if needs_gap { " " } else { "" };
    format!("{gap}{words}")
}

/// `text` with the words `spoken` put in at `cursor` (a byte offset, moved back to a character's start), and where the
/// cursor is after them.
pub fn spoken_into(text: &str, cursor: usize, spoken: &str, language: Language) -> (String, usize) {
    let mut at = cursor.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let inserted = spoken_after(&text[..at], spoken, language);
    (
        format!("{}{inserted}{}", &text[..at], &text[at..]),
        at + inserted.len(),
    )
}

/// The problem a recognition status of Windows (`SpeechRecognitionResultStatus`) tells, if it tells one: a finished
/// phrase, a pause long enough and a stop are no problem.
pub fn problem_of_status(status: i32) -> Option<Problem> {
    match status {
        // Success, UserCanceled, TimeoutExceeded, PauseLimitExceeded.
        0 | 5 | 7 | 8 => None,
        // TopicLanguageNotSupported, GrammarLanguageMismatch.
        1 | 2 => Some(Problem::Language),
        9 => Some(Problem::Network),
        10 => Some(Problem::NoMicrophone),
        _ => Some(Problem::Failed),
    }
}

/// The online speech recognition is off: the person has not accepted it in the system's settings.
const PRIVACY_NOT_ACCEPTED: u32 = 0x8004_5509;
/// The system refused the app the microphone.
const ACCESS_DENIED: u32 = 0x8007_0005;

/// The problem an error code of Windows tells when listening could not start.
pub fn problem_of_error(code: i32) -> Problem {
    match code as u32 {
        PRIVACY_NOT_ACCEPTED => Problem::OnlineOff,
        ACCESS_DENIED => Problem::Blocked,
        _ => Problem::Failed,
    }
}

#[cfg(test)]
mod tests;
