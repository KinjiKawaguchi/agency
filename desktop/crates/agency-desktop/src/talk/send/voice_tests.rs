//! Voice input in the box: a fake recognizer is told what to hear, and the tests read the field, the draft, the node and
//! the key. What is heard goes into the field and nowhere else; a send stops the listening first; a system with no
//! recognizer draws no button.
use super::tests::{QUEUED, input_of, parts};
use super::voice::{Listening, Speech, problem_line};
use super::{ComposerView, Parts};
use agency_proto::{Message, Signed};
use desktop_client::{Error, talk::MessageAnswer};
use desktop_speech::{Agreement, Heard, Language, Problem, Recognizer, Session, Sink};
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::{Root, input::Position};
use std::sync::{Arc, Mutex};

/// What the fake recognizer was asked, and the sink of the listening under way.
#[derive(Default)]
pub(in crate::talk) struct Calls {
    pub(in crate::talk) languages: Vec<Language>,
    pub(in crate::talk) sink: Option<Sink>,
    pub(in crate::talk) stops: usize,
    /// Listenings that were let go (their session dropped).
    pub(in crate::talk) dropped: usize,
}

struct FakeRecognizer {
    sends_away: bool,
    state: Arc<Mutex<Calls>>,
}

struct FakeSession(Arc<Mutex<Calls>>);

impl Session for FakeSession {
    fn stop(&mut self) {
        self.0.lock().unwrap().stops += 1;
    }
}

impl Drop for FakeSession {
    fn drop(&mut self) {
        self.0.lock().unwrap().dropped += 1;
    }
}

impl Recognizer for FakeRecognizer {
    fn listen(&self, language: Language, sink: Sink) -> Box<dyn Session> {
        let mut state = self.state.lock().unwrap();
        state.languages.push(language);
        state.sink = Some(sink);
        Box::new(FakeSession(self.state.clone()))
    }

    fn sends_audio_away(&self) -> bool {
        self.sends_away
    }
}

struct Rig<'a> {
    view: Entity<ComposerView>,
    visual: &'a mut VisualTestContext,
    heard: Arc<Mutex<Calls>>,
    node: Arc<Mutex<super::tests::FakeNode>>,
    key: Arc<Mutex<super::tests::FakeKey>>,
    agreement: Agreement,
}

/// Voice input with a fake recognizer, and what it is asked.
pub(in crate::talk) fn fake_speech(sends_away: bool) -> (Speech, Arc<Mutex<Calls>>) {
    let heard = Arc::new(Mutex::new(Calls::default()));
    let speech = Speech {
        recognizer: Arc::new(FakeRecognizer {
            sends_away,
            state: heard.clone(),
        }),
        agreement: Agreement::default(),
    };
    (speech, heard)
}

fn rig(cx: &mut TestAppContext, sends_away: bool, words: Words) -> Rig<'_> {
    rig_answering(cx, sends_away, words, vec![QUEUED])
}

/// A box whose node answers `answers` (none: it does not answer).
fn rig_answering(
    cx: &mut TestAppContext,
    sends_away: bool,
    words: Words,
    answers: Vec<Result<MessageAnswer, Error>>,
) -> Rig<'_> {
    let (speech, heard) = fake_speech(sends_away);
    let agreement = speech.agreement.clone();
    let (parts, key, node) = parts(answers, true, None);
    let (view, visual) = window(
        cx,
        Parts {
            speech: Some(speech),
            ..parts
        },
        words,
    );
    Rig {
        view,
        visual,
        heard,
        node,
        key,
        agreement,
    }
}

fn window(
    cx: &mut TestAppContext,
    parts: Parts,
    words: Words,
) -> (Entity<ComposerView>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let composer = cx.new(|cx| ComposerView::new(parts, words, window, cx));
        view = Some(composer.clone());
        Root::new(composer, window, cx)
    });
    visual.run_until_parked();
    (view.unwrap(), visual)
}

impl Rig<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        self.visual.run_until_parked();
        let bounds = self.visual.debug_bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }

    fn hear(&mut self, what: Heard) {
        let sink = self.heard.lock().unwrap().sink.clone().expect("listening");
        sink(what);
        self.visual.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        let text = text.to_owned();
        self.view.update_in(self.visual, |view, window, cx| {
            view.write(&text, window, cx);
        });
        self.visual.run_until_parked();
    }

    fn field(&mut self) -> String {
        self.view.read_with(self.visual, |view, cx| view.text(cx))
    }

    fn listening(&mut self) -> Listening {
        self.view
            .read_with(self.visual, |view, _| view.voice.listening.clone())
    }

    fn problem(&mut self) -> Option<Problem> {
        self.view
            .read_with(self.visual, |view, _| view.voice.problem)
    }

    /// Puts the cursor after the words, as typing them would.
    fn cursor_to_end(&mut self) {
        self.view.update_in(self.visual, |view, window, cx| {
            view.input.update(cx, |input, cx| {
                let end = input.value().encode_utf16().count() as u32;
                input.set_cursor_position(Position::new(0, end), window, cx);
            });
        });
        self.visual.run_until_parked();
    }

    fn listens(&self) -> usize {
        self.heard.lock().unwrap().languages.len()
    }
}

#[gpui::test]
fn a_system_without_a_recognizer_draws_no_button_and_the_box_sends_as_before(
    cx: &mut TestAppContext,
) {
    let (parts, key, node) = parts(vec![QUEUED], true, None);
    let (view, visual) = window(cx, parts, Words::English);
    assert!(visual.debug_bounds("composer-voice").is_none());
    view.update_in(visual, |view, window, cx| view.write("Hello", window, cx));
    visual.run_until_parked();
    let bounds = visual.debug_bounds("composer-send").unwrap();
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(key.lock().unwrap().asked.len(), 1);
    assert_eq!(node.lock().unwrap().posted.len(), 1);
}

#[gpui::test]
fn a_recognizer_that_sends_the_audio_away_listens_only_after_the_person_agreed(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, true, Words::English);
    box_.click("composer-voice");
    assert_eq!(box_.listens(), 0, "nothing is heard before the agreement");
    assert!(box_.is_drawn("composer-voice-agreement"));
    box_.click("composer-voice-not-now");
    assert_eq!(box_.listens(), 0);
    assert_eq!(box_.listening(), Listening::Idle);
    assert!(!box_.agreement.is_given());
    box_.click("composer-voice");
    box_.click("composer-voice-agree");
    assert!(box_.agreement.is_given());
    assert_eq!(
        box_.heard.lock().unwrap().languages,
        vec![Language::English]
    );
    assert_eq!(
        box_.listening(),
        Listening::On {
            guess: String::new()
        }
    );
    // Once agreed, a later press listens at once.
    box_.hear(Heard::Ended(None));
    box_.click("composer-voice");
    assert_eq!(box_.listens(), 2);
}

#[gpui::test]
fn a_recognizer_that_keeps_the_audio_listens_at_the_first_press_in_the_app_s_language(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, false, Words::Japanese);
    box_.click("composer-voice");
    assert!(!box_.is_drawn("composer-voice-agreement"));
    assert_eq!(
        box_.heard.lock().unwrap().languages,
        vec![Language::Japanese]
    );
}

#[gpui::test]
fn finished_words_go_into_the_field_and_the_draft_and_a_guess_goes_into_neither(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, false, Words::English);
    box_.write("Where are");
    box_.cursor_to_end();
    box_.click("composer-voice");
    box_.hear(Heard::Guess("we on".into()));
    assert_eq!(box_.field(), "Where are");
    assert!(box_.is_drawn("composer-voice-guess"));
    box_.hear(Heard::Finished("we on the sign-in page?".into()));
    assert_eq!(box_.field(), "Where are we on the sign-in page?");
    let kept = box_
        .view
        .read_with(box_.visual, |view, _| view.drafts.of(&view.place));
    assert_eq!(kept, "Where are we on the sign-in page?");
    assert_eq!(
        box_.listening(),
        Listening::On {
            guess: String::new()
        }
    );
    // The voice sends nothing and asks the key for nothing.
    assert!(box_.node.lock().unwrap().posted.is_empty());
    assert!(box_.key.lock().unwrap().asked.is_empty());
}

#[gpui::test]
fn a_send_stops_the_listening_first_and_signs_only_what_is_in_the_field(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, false, Words::English);
    box_.click("composer-voice");
    box_.hear(Heard::Finished("Ship it".into()));
    let late = box_.heard.lock().unwrap().sink.clone().unwrap();
    box_.hear(Heard::Guess("and also".into()));
    box_.click("composer-send");
    assert_eq!(box_.listening(), Listening::Idle);
    assert_eq!(
        box_.heard.lock().unwrap().dropped,
        1,
        "the listening is let go"
    );
    let posted = box_.node.lock().unwrap().posted.clone();
    assert_eq!(posted.len(), 1);
    let message: Signed<Message> = input_of(&posted[0]).message;
    assert_eq!(message.body.text, "Ship it");
    // Words the recognizer finishes after the send reach no field.
    late(Heard::Finished("and also this".into()));
    box_.visual.run_until_parked();
    assert_eq!(box_.field(), "");
}

#[gpui::test]
fn nothing_is_heard_into_a_field_that_a_send_holds(cx: &mut TestAppContext) {
    let mut box_ = rig_answering(cx, false, Words::English, Vec::new());
    box_.write("Ship it");
    box_.click("composer-send");
    assert!(
        box_.is_drawn("composer-send-again"),
        "the node did not answer"
    );
    box_.click("composer-voice");
    assert_eq!(box_.listens(), 0);
    assert_eq!(box_.listening(), Listening::Idle);
}

#[gpui::test]
fn a_second_press_asks_the_recognizer_to_stop_and_its_end_ends_the_listening(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, false, Words::English);
    box_.click("composer-voice");
    box_.click("composer-voice");
    assert_eq!(box_.heard.lock().unwrap().stops, 1);
    // The words being said when the person pressed still go in.
    box_.hear(Heard::Finished("last words".into()));
    assert_eq!(box_.field(), "last words");
    box_.hear(Heard::Ended(None));
    assert_eq!(box_.listening(), Listening::Idle);
    assert_eq!(box_.problem(), None);
}

#[gpui::test]
fn a_problem_is_said_and_typing_goes_on(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, false, Words::English);
    box_.click("composer-voice");
    box_.hear(Heard::Ended(Some(Problem::Blocked)));
    assert_eq!(box_.listening(), Listening::Idle);
    assert_eq!(box_.problem(), Some(Problem::Blocked));
    assert!(box_.is_drawn("composer-voice-problem"));
    box_.write("Typed instead");
    assert_eq!(box_.field(), "Typed instead");
    // The next press starts again and the problem goes.
    box_.click("composer-voice");
    assert_eq!(box_.problem(), None);
    assert_eq!(box_.listens(), 2);
}

#[gpui::test]
fn another_window_taking_the_focus_stops_the_listening(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, false, Words::English);
    box_.click("composer-voice");
    box_.hear(Heard::Guess("half".into()));
    box_.visual.update(|window, _| window.activate_window());
    box_.visual.run_until_parked();
    assert_ne!(
        box_.listening(),
        Listening::Idle,
        "coming to the front stops nothing"
    );
    box_.visual.deactivate_window();
    box_.visual.run_until_parked();
    assert_eq!(box_.listening(), Listening::Idle);
    assert_eq!(box_.heard.lock().unwrap().dropped, 1);
    assert_eq!(box_.field(), "");
}

#[test]
fn each_problem_has_its_own_sentence() {
    let problems = [
        Problem::NoMicrophone,
        Problem::Blocked,
        Problem::OnlineOff,
        Problem::Network,
        Problem::Language,
        Problem::Failed,
    ];
    let lines: Vec<_> = problems
        .iter()
        .map(|problem| problem_line(Words::English, *problem))
        .collect();
    for (index, line) in lines.iter().enumerate() {
        assert!(!lines[..index].contains(line), "{line}");
    }
    assert_eq!(
        problem_line(Words::English, Problem::OnlineOff),
        Words::English.voice_online_off()
    );
}
