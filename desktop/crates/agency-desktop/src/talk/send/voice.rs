//! Voice input in the box: the system's recognizer turns speech into words in the field, and nothing else. Only words
//! the recognizer finished go in, at the cursor, as part of the draft; what it still guesses at is shown apart and let
//! go when the listening stops. Nothing is sent, signed or read as a command by the voice: a send, by the button or the
//! keys, stops the listening first, so that what is signed is what is in the field.
//!
//! The app listens only while the person asked it to: it stops when they press the button again, send, leave the
//! conversation or the page, or another window takes the focus. A recognizer that sends the audio away (Windows'
//! dictation, to Microsoft's online recognition) listens only after the person agreed in this run of the app. A system
//! with no recognizer (Linux) draws no button, and the box is as it was.
use super::ComposerView;
use desktop_components::Prose;
use desktop_speech::{Agreement, Heard, Language, Problem, Recognizer, Session, spoken_after};
use desktop_words::Words;
use futures::{StreamExt, channel::mpsc};
use gpui::{Context, Subscription, Task, Window, div, prelude::*};
use gpui_component::{ActiveTheme, Disableable, Selectable, button::*};
use std::sync::Arc;

/// The system's recognizer and the person's agreement to where it sends the audio, shared by every box of the app.
#[derive(Clone)]
pub struct Speech {
    pub recognizer: Arc<dyn Recognizer>,
    pub agreement: Agreement,
}

impl Speech {
    /// The system's recognizer, or none on a system that has none.
    pub fn of_system() -> Option<Self> {
        desktop_speech::system().map(|recognizer| Self {
            recognizer,
            agreement: Agreement::default(),
        })
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) enum Listening {
    #[default]
    Idle,
    /// The person is asked to agree that the audio leaves the machine; nothing is heard.
    Agreeing,
    /// The recognizer listens; `guess` is what it is still guessing at.
    On { guess: String },
}

/// The voice of one box.
#[derive(Default)]
pub(super) struct Voice {
    pub(super) speech: Option<Speech>,
    pub(super) listening: Listening,
    pub(super) problem: Option<Problem>,
    session: Option<Box<dyn Session>>,
    heard: Option<Task<()>>,
    activation: Option<Subscription>,
}

impl Voice {
    pub(super) fn new(speech: Option<Speech>) -> Self {
        Self {
            speech,
            ..Self::default()
        }
    }
}

/// The language the person speaks in: the app's.
fn language_of(words: Words) -> Language {
    match words {
        Words::English => Language::English,
        Words::Japanese => Language::Japanese,
    }
}

impl ComposerView {
    /// The button: starts listening, or asks first where the audio goes; while listening, stops it.
    pub(super) fn press_voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(speech) = self.voice.speech.clone() else {
            return;
        };
        match self.voice.listening {
            Listening::On { .. } => {
                // The words being said may still be finished; the recognizer tells the end.
                if let Some(session) = self.voice.session.as_mut() {
                    session.stop();
                }
            }
            Listening::Agreeing => {}
            Listening::Idle => {
                self.voice.problem = None;
                if speech.recognizer.sends_audio_away() && !speech.agreement.is_given() {
                    self.voice.listening = Listening::Agreeing;
                } else {
                    self.listen(&speech, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// The person agreed that the audio goes to the recognizer's service: it is kept for this run, and listening starts.
    pub(super) fn agree_to_voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(speech) = self.voice.speech.clone() else {
            return;
        };
        speech.agreement.give();
        self.listen(&speech, window, cx);
        cx.notify();
    }

    /// The person did not agree: nothing is heard.
    pub(super) fn decline_voice(&mut self, cx: &mut Context<Self>) {
        self.voice.listening = Listening::Idle;
        cx.notify();
    }

    fn listen(&mut self, speech: &Speech, window: &mut Window, cx: &mut Context<Self>) {
        let (told, mut heard) = mpsc::unbounded();
        let sink = Arc::new(move |what: Heard| {
            // A listening that was let go has no one to tell.
            let _ = told.unbounded_send(what);
        });
        self.voice.listening = Listening::On {
            guess: String::new(),
        };
        self.voice.session = Some(speech.recognizer.listen(language_of(self.words), sink));
        self.voice.heard = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some(what) = heard.next().await {
                if this
                    .update_in(cx, |this, window, cx| this.hear(what, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
        self.voice.activation = Some(cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.stop_voice(cx);
            }
        }));
    }

    fn hear(&mut self, heard: Heard, window: &mut Window, cx: &mut Context<Self>) {
        match heard {
            Heard::Finished(words) => {
                let language = language_of(self.words);
                self.input.update(cx, |input, cx| {
                    let text = input.value();
                    let before = text.get(..input.cursor()).unwrap_or(text.as_ref());
                    let inserted = spoken_after(before, &words, language);
                    if !inserted.is_empty() {
                        input.insert(inserted, window, cx);
                    }
                });
                self.voice.listening = Listening::On {
                    guess: String::new(),
                };
            }
            Heard::Guess(guess) => self.voice.listening = Listening::On { guess },
            Heard::Ended(problem) => {
                self.stop_voice(cx);
                self.voice.problem = problem;
            }
        }
        cx.notify();
    }

    /// Stops at once and lets go of what was not finished: for a send, leaving the conversation or the page, another
    /// window, and the end the recognizer told. Nothing heard after it reaches the field.
    pub(in crate::talk) fn stop_voice(&mut self, cx: &mut Context<Self>) {
        let was_on = self.voice.listening != Listening::Idle;
        self.voice.listening = Listening::Idle;
        self.voice.session = None;
        self.voice.heard = None;
        self.voice.activation = None;
        if was_on {
            cx.notify();
        }
    }

    /// The button, what the recognizer still guesses at, the agreement, and the problem that ended a listening.
    pub(super) fn voice_parts(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        self.voice.speech.as_ref()?;
        let words = self.words;
        let muted = cx.theme().muted_foreground;
        let is_on = matches!(self.voice.listening, Listening::On { .. });
        let button = Button::new("composer-voice")
            .debug_selector(|| "composer-voice".into())
            .label(if is_on {
                words.voice_stop()
            } else {
                words.voice_speak()
            })
            .selected(is_on)
            // A send under way holds the field as it was signed: nothing is heard into it.
            .disabled(self.holds_signed_message())
            .on_click(cx.listener(|this, _, window, cx| this.press_voice(window, cx)));
        let mut parts = div().flex().flex_col().gap_2().child(div().child(button));
        match &self.voice.listening {
            Listening::On { guess } => {
                let line = if guess.is_empty() {
                    words.voice_listening().to_owned()
                } else {
                    guess.clone()
                };
                parts = parts.child(
                    div()
                        .debug_selector(|| "composer-voice-guess".into())
                        .text_color(muted)
                        .child(Prose::new(line)),
                );
            }
            Listening::Agreeing => parts = parts.child(self.agreement(cx)),
            Listening::Idle => {}
        }
        if let Some(problem) = self.voice.problem {
            parts = parts.child(
                div()
                    .debug_selector(|| "composer-voice-problem".into())
                    .text_color(crate::colors::attention_text(cx.theme()))
                    .child(Prose::new(problem_line(words, problem))),
            );
        }
        Some(parts)
    }

    fn agreement(&self, cx: &mut Context<Self>) -> gpui::Div {
        let words = self.words;
        div()
            .debug_selector(|| "composer-voice-agreement".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(Prose::new(words.voice_agreement()))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("composer-voice-agree")
                            .debug_selector(|| "composer-voice-agree".into())
                            .primary()
                            .label(words.voice_agree())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.agree_to_voice(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("composer-voice-not-now")
                            .debug_selector(|| "composer-voice-not-now".into())
                            .label(words.voice_not_now())
                            .on_click(cx.listener(|this, _, _, cx| this.decline_voice(cx))),
                    ),
            )
    }
}

/// The sentence of a problem, which says what to change and that typing goes on.
pub(super) fn problem_line(words: Words, problem: Problem) -> &'static str {
    match problem {
        Problem::NoMicrophone => words.voice_no_microphone(),
        Problem::Blocked => words.voice_blocked(),
        Problem::OnlineOff => words.voice_online_off(),
        Problem::Network => words.voice_network(),
        Problem::Language => words.voice_language(),
        Problem::Failed => words.voice_failed(),
    }
}
