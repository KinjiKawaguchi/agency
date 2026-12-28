//! A request that the node no longer holds: the page stops waiting, says so, and asks again only when the person presses.
use super::*;
use desktop_decide::Awaited;

impl Page<'_> {
    fn node_says(&mut self, requests: Requests) {
        self.node.lock().unwrap().requests = requests;
    }

    fn reads(&self) -> usize {
        self.node.lock().unwrap().reads
    }

    fn why_open(&mut self) -> bool {
        self.view
            .read_with(self.visual, |view, _| view.is_why_open())
    }
}

/// A page that asked under the name `Desk app`, whose request the node has let go since.
fn with_an_ended_request(cx: &mut TestAppContext) -> Page<'_> {
    let mut page = open(cx, Words::English);
    page.write("Desk app");
    page.click("pair-ask");
    page.node_says(Requests::LetGo);
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Ended { .. }));
    page
}

#[gpui::test]
fn a_page_whose_request_ended_offers_to_ask_again_and_asks_nothing_by_itself(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    assert!(page.is_drawn("pair-ask-again"));
    assert!(page.is_drawn("pair-why"));
    assert!(!page.is_drawn("pair-code"));
    assert!(!page.is_drawn("pair-how"));
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Ended { .. }));
    assert_eq!(page.asked().len(), 1);
    assert_eq!(page.added.load(Ordering::SeqCst), 0);
}

/// An approval taken while the request was open can add the app later: a change that waited for the root's presence, or one
/// stored between the two reads that the node's answer is made of.
#[gpui::test]
fn a_page_whose_request_ended_is_added_without_a_press_once_the_node_lists_its_key(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Added { .. }));
    assert_eq!(page.asked().len(), 1);
    assert_eq!(page.added.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn the_line_the_button_and_the_reason_are_the_words_of_a_request_that_ended(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    let line = page
        .view
        .read_with(page.visual, |view, _| view.state_line());
    assert_eq!(line, Words::English.pairing_request_ended());
    assert!(
        !page.is_drawn("pair-ended-why"),
        "the reason is behind the ⓘ"
    );
    page.click("pair-why");
    assert!(page.why_open());
    assert!(page.is_drawn("pair-ended-why"));
    page.wait(6);
    assert!(
        page.why_open(),
        "a read that changes nothing leaves it open"
    );
    page.click("pair-why");
    assert!(!page.why_open());
    assert_eq!(page.asked().len(), 1, "reading the reason asks nothing");
}

#[gpui::test]
fn asking_again_sends_the_same_key_and_name_and_the_page_is_added_once_that_key_is_listed(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    page.click("pair-why");
    page.node_says(Requests::Held);
    page.click("pair-ask-again");
    let asked = page.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1], asked[0]);
    assert!(matches!(page.screen(), Screen::Waiting { .. }));
    assert_eq!(page.screen().code(), Some(public_key().pairing_code()));
    assert!(!page.why_open(), "the reason goes with the ended request");
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Added { .. }));
    assert_eq!(page.added.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn asking_again_that_does_not_go_says_why_and_the_person_may_press_again(cx: &mut TestAppContext) {
    let mut page = with_an_ended_request(cx);
    page.node.lock().unwrap().ask_failure = Some(NodeFailure::Unreachable);
    page.click("pair-ask-again");
    assert_eq!(
        page.screen(),
        Screen::NotAdded {
            name: "Desk app".to_owned(),
            problem: None,
            failure: Some(Failure::Unreachable),
        }
    );
    assert!(page.is_drawn("pair-ask"));
}

#[gpui::test]
fn a_list_that_is_not_read_or_does_not_name_the_requests_leaves_the_page_waiting(
    cx: &mut TestAppContext,
) {
    for says in [Requests::Unread, Requests::NotSaid] {
        let mut page = open(cx, Words::English);
        page.click("pair-ask");
        let reads = page.reads();
        page.node_says(says);
        page.wait(6);
        assert!(page.reads() > reads);
        assert!(matches!(page.screen(), Screen::Waiting { .. }));
        assert!(page.is_drawn("pair-code"));
        assert!(!page.is_drawn("pair-ask-again"));
    }
}

/// The read under way when the page is wanted for another org was for the orgs awaited before: its answer adds nothing.
#[gpui::test]
fn a_page_whose_request_ended_and_that_is_wanted_for_another_org_is_added_by_that_org_alone(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    let awaited = Awaited::RefusedBy {
        org: Id::parse("lab").unwrap(),
        signing: Id::parse("old-device").unwrap(),
    };
    page.view
        .update(page.visual, |view, cx| view.start_again(awaited, cx));
    page.node.lock().unwrap().lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Ended { .. }));
    assert_eq!(page.added.load(Ordering::SeqCst), 0);
    page.node.lock().unwrap().lab_lists_the_key = true;
    page.wait(6);
    assert!(matches!(page.screen(), Screen::Added { .. }));
    assert_eq!(page.added.load(Ordering::SeqCst), 1);
    assert_eq!(page.asked().len(), 1);
}

/// A box that offers the page wants it for an org: that opens the page as it stands, and only the press asks again.
#[gpui::test]
fn a_page_whose_request_ended_and_that_is_wanted_again_asks_only_when_the_person_presses(
    cx: &mut TestAppContext,
) {
    let mut page = with_an_ended_request(cx);
    page.view.update(page.visual, |view, cx| {
        view.start_again(Awaited::AnyOrg, cx);
    });
    page.visual.run_until_parked();
    assert!(matches!(page.screen(), Screen::Ended { .. }));
    assert_eq!(page.asked().len(), 1);
}
