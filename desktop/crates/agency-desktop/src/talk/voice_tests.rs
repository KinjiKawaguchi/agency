//! The box of a conversation stops listening when the person leaves the conversation or the talk page: nothing is
//! heard into a field no one sees.
use super::Drafts;
use super::send::voice_tests::fake_speech;
use super::tests::{agent, click, conversation_of, list, open_speaking};
use desktop_speech::Heard;
use gpui::TestAppContext;
use std::sync::{Arc, atomic::AtomicUsize};

#[gpui::test]
fn leaving_the_conversation_or_the_page_stops_the_listening(cx: &mut TestAppContext) {
    let (speech, calls) = fake_speech(false);
    let counts = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (talk, visual) = open_speaking(
        cx,
        list(vec![agent("app", "Lead", None, false)], &[]),
        counts,
        Ok(Some(conversation_of("Lead"))),
        Drafts::default(),
        Some(speech),
    );
    click(visual, "talk-row-0");
    click(visual, "composer-voice");
    assert_eq!(calls.lock().unwrap().languages.len(), 1);
    click(visual, "conversation-back");
    assert_eq!(calls.lock().unwrap().dropped, 1, "back stops it");

    click(visual, "talk-row-0");
    click(visual, "composer-voice");
    assert_eq!(calls.lock().unwrap().languages.len(), 2);
    talk.update(visual, |talk, cx| talk.pause_conversation(cx));
    visual.run_until_parked();
    assert_eq!(calls.lock().unwrap().dropped, 2, "another page stops it");
    // What the recognizer tells after it was let go reaches no field.
    let late = calls.lock().unwrap().sink.clone().unwrap();
    late(Heard::Finished("too late".into()));
    visual.run_until_parked();
    let place = talk
        .read_with(visual, |talk, _| talk.open_place().cloned())
        .unwrap();
    let field = talk.read_with(visual, |talk, cx| talk.composers[&place].read(cx).text(cx));
    assert_eq!(field, "");
}
