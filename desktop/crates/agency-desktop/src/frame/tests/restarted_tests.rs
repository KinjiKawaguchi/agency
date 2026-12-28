//! An account in two orgs whose app is closed while a new key waits to be added: started again, the app signs with the old key for
//! the orgs that list it and for no other, and goes on asking for the same new key, which takes the old one's place once no org
//! is lost by it.
use super::awaited_tests::{
    Machine, Node, agents, device_of, open_added, refused, start_on, taken,
};
use super::*;
use crate::pair::SignsFor;
use crate::talk::{ComposerView, TalkSigning};
use agency_proto::Id;
use std::collections::BTreeSet;

/// The app was closed while its second key waits in both orgs, after acme refused the first one. The code to compare is given.
fn close_while_the_new_key_waits(
    cx: &mut TestAppContext,
    node: &Node,
    machine: &Machine,
) -> String {
    let mut frame = open_added(cx, node, machine);
    node.list("acme", &[]);
    node.remove(1);
    frame.click("composer-send");
    assert_eq!(node.posted(), [refused("acme")]);
    frame.click("composer-add");
    frame.click("pair-ask");
    frame.click("pair-new-key");
    frame.click("pair-ask");
    assert!(frame.is_waiting());
    let code = frame.code();
    close(frame);
    code
}

fn close(frame: Harness<'_>) {
    let Harness { visual, .. } = frame;
    visual.update(|window, _| window.remove_window());
    visual.run_until_parked();
}

impl Harness<'_> {
    /// The code of the request that waits.
    fn code(&mut self) -> String {
        self.visual.run_until_parked();
        let add = self.frame.read_with(self.visual, |frame, _| {
            frame.add.clone().expect("the frame has the page")
        });
        add.read_with(self.visual, |add, _| {
            add.screen().code().expect("a request waits")
        })
    }

    /// The person opens the page from the conversation they are on and asks, then goes back.
    fn ask_and_go_back(&mut self) {
        self.click("composer-add");
        self.click("pair-ask");
        assert!(self.is_waiting());
        self.click("pair-back");
    }

    /// The box of the conversation with the agent of `row`, which was opened.
    fn composer(&mut self, row: usize) -> Entity<ComposerView> {
        self.visual.run_until_parked();
        let place = desktop_talk::Place::of(&agents()[row]);
        self.talk.read_with(self.visual, |talk, _| {
            talk.composer_at(&place).expect("the box was opened")
        })
    }

    fn is_not_added_in(&mut self, row: usize) -> bool {
        self.composer(row).read_with(self.visual, |composer, _| {
            matches!(composer.signing(), TalkSigning::NotAdded)
        })
    }
}

#[gpui::test]
fn after_a_restart_the_old_key_signs_for_the_org_that_lists_it_until_both_list_the_new_one(
    cx: &mut TestAppContext,
) {
    let (node, machine) = (Node::default(), Machine::default());
    let code = close_while_the_new_key_waits(cx, &node, &machine);
    let mut frame = start_on(cx, &node, &machine);
    assert_eq!(frame.device(), None, "nothing signs before the press");
    frame.ask_and_go_back();
    assert_eq!(frame.code(), code, "the same request goes on");
    assert_eq!(frame.device(), Some(device_of(1)));
    assert!(frame.is_not_added_in(0), "acme removed the old key");
    assert!(!frame.is_drawn("composer-send"));
    frame.send_in("talk-row-1");
    assert_eq!(node.posted(), [refused("acme"), taken("lab")]);
    node.list("acme", &[2]);
    for _ in 0..2 {
        frame.wait(5);
        assert!(frame.is_waiting(), "lab lists the old key alone");
        assert_eq!(frame.device(), Some(device_of(1)));
        assert!(frame.is_not_added_in(0));
    }
    node.list("lab", &[1, 2]);
    frame.wait(5);
    assert!(!frame.is_waiting());
    assert_eq!(frame.device(), Some(device_of(2)));
    assert!(!frame.is_not_added_in(0));
    frame.send_in("talk-row-2");
    frame.send_in("talk-row-0");
    assert_eq!(
        node.posted(),
        [refused("acme"), taken("lab"), taken("lab"), taken("acme")]
    );
}

/// The decide box signs with the same key as the talk box, for the same orgs, and with the new key for every org.
#[gpui::test]
fn the_decide_box_signs_with_the_old_key_for_the_orgs_that_list_it_alone(cx: &mut TestAppContext) {
    let (node, machine) = (Node::default(), Machine::default());
    close_while_the_new_key_waits(cx, &node, &machine);
    let mut frame = start_on(cx, &node, &machine);
    frame.ask_and_go_back();
    let signs_for = |frame: &mut Harness<'_>| {
        frame
            .inbox
            .read_with(frame.visual, |inbox, _| inbox.signs_for().clone())
    };
    let listed = |frame: &mut Harness<'_>| {
        frame
            .inbox
            .read_with(frame.visual, |inbox, _| inbox.listed_with(&device_of(1)))
    };
    let lab = BTreeSet::from([Id::parse("lab").unwrap()]);
    assert_eq!(signs_for(&mut frame), SignsFor::Only(lab.clone()));
    assert_eq!(listed(&mut frame), lab, "the list read comes with the key");
    node.list("lab", &[]);
    frame.wait(5);
    assert_eq!(signs_for(&mut frame), SignsFor::Only([].into()));
    assert!(listed(&mut frame).is_empty(), "and each one read after it");
    node.list("lab", &[2]);
    frame.wait(5);
    assert_eq!(frame.device(), Some(device_of(2)));
    assert_eq!(signs_for(&mut frame), SignsFor::EveryOrg);
}

/// Both orgs list the old key when the app starts again, and lab removes it then.
#[gpui::test]
fn an_org_that_removes_the_old_key_after_the_restart_gets_nothing_more_signed_with_it(
    cx: &mut TestAppContext,
) {
    let (node, machine) = (Node::default(), Machine::default());
    close_while_the_new_key_waits(cx, &node, &machine);
    node.list("acme", &[1]);
    let mut frame = start_on(cx, &node, &machine);
    frame.ask_and_go_back();
    frame.click("composer-send");
    frame.send_in("talk-row-1");
    let sent = [refused("acme"), taken("acme"), taken("lab")];
    assert_eq!(node.posted(), sent);
    frame.wait(5);
    let composer = frame.composer(1);
    let is_listed = |frame: &mut Harness<'_>| {
        composer.read_with(frame.visual, |composer, _| composer.is_signer_listed())
    };
    assert_eq!(is_listed(&mut frame), Some(true));
    node.list("lab", &[]);
    frame.wait(5);
    assert_eq!(is_listed(&mut frame), Some(false));
    assert!(frame.is_waiting());
    assert!(frame.is_not_added_in(1) && !frame.is_not_added_in(0));
    // A conversation of lab that was not open yet says so too, and so does the open one.
    frame.click("conversation-back");
    frame.click("talk-row-2");
    assert!(frame.is_not_added_in(2));
    assert_eq!(node.posted(), sent);
    node.list("acme", &[]);
    frame.wait(5);
    assert!(frame.is_not_added_in(0), "no org lists the old key");
    node.list("lab", &[2]);
    frame.wait(5);
    assert_eq!(frame.device(), Some(device_of(2)));
    frame.click("composer-send");
    assert_eq!(node.posted().last(), Some(&taken("lab")));
}

/// The node's list still has the device while a post finds it gone: the reads that follow leave what that box says.
#[gpui::test]
fn a_read_that_changes_nothing_for_an_org_leaves_what_its_box_says(cx: &mut TestAppContext) {
    let (node, machine) = (Node::default(), Machine::default());
    close_while_the_new_key_waits(cx, &node, &machine);
    let mut frame = start_on(cx, &node, &machine);
    frame.ask_and_go_back();
    node.refuse_posts_to("lab");
    frame.send_in("talk-row-1");
    let composer = frame.composer(1);
    for _ in 0..2 {
        frame.wait(5);
        assert!(composer.read_with(frame.visual, |composer, _| composer.has_failure()));
        assert!(!frame.is_not_added_in(1));
    }
}

/// While the app runs, the org that removed the old key gets nothing more signed with it either.
#[gpui::test]
fn the_org_that_removed_the_key_gets_nothing_more_once_the_new_one_waits(cx: &mut TestAppContext) {
    let (node, machine) = (Node::default(), Machine::default());
    let mut frame = open_added(cx, &node, &machine);
    node.list("acme", &[]);
    node.remove(1);
    frame.click("composer-send");
    frame.click("composer-add");
    frame.click("pair-ask");
    assert!(!frame.is_not_added_in(0), "no new key waits yet");
    frame.click("pair-new-key");
    frame.click("pair-ask");
    assert!(frame.is_waiting() && frame.is_not_added_in(0));
    frame.click("pair-back");
    frame.send_in("talk-row-1");
    assert_eq!(node.posted(), [refused("acme"), taken("lab")]);
}

/// The node takes the request after the restart and does not give its list at first; by the time it does, acme lists the new key.
#[gpui::test]
fn an_old_key_is_looked_for_before_the_new_one_counts_as_added(cx: &mut TestAppContext) {
    let (node, machine) = (Node::default(), Machine::default());
    close_while_the_new_key_waits(cx, &node, &machine);
    let mut frame = start_on(cx, &node, &machine);
    node.hide_the_list(true);
    frame.ask_and_go_back();
    assert_eq!(frame.device(), None);
    node.list("acme", &[2]);
    node.hide_the_list(false);
    for _ in 0..2 {
        frame.wait(5);
        assert!(frame.is_waiting());
        assert_eq!(frame.device(), Some(device_of(1)));
    }
}

/// One read finds that acme removed the old key and that lab lists the new one too, so the new key takes over. Each org has a
/// message that the old key signed and whose answer never came.
#[gpui::test]
fn after_the_takeover_what_the_old_key_signed_goes_again_only_to_the_org_that_lists_it(
    cx: &mut TestAppContext,
) {
    let (node, machine) = (Node::default(), Machine::default());
    close_while_the_new_key_waits(cx, &node, &machine);
    node.list("acme", &[1]);
    let mut frame = start_on(cx, &node, &machine);
    frame.ask_and_go_back();
    node.leave_posts_unanswered(true);
    frame.click("composer-send");
    frame.send_in("talk-row-1");
    let sent = [refused("acme"), taken("acme"), taken("lab")];
    assert_eq!(node.posted(), sent);
    node.leave_posts_unanswered(false);
    node.list("acme", &[]);
    node.list("lab", &[1, 2]);
    frame.wait(5);
    assert_eq!(frame.device(), Some(device_of(2)));
    let listed = frame
        .inbox
        .read_with(frame.visual, |inbox, _| inbox.listed_with(&device_of(1)));
    assert_eq!(listed, BTreeSet::from([Id::parse("lab").unwrap()]));
    frame.click("conversation-back");
    frame.click("talk-row-0");
    assert!(frame.is_drawn("composer-ended"));
    assert_eq!(node.posted(), sent, "acme removed the key that signed it");
    let acme = frame.composer(0);
    assert!(acme.read_with(frame.visual, |composer, _| composer.is_ended()));
    frame.click("conversation-back");
    frame.click("talk-row-1");
    frame.click("composer-send-again");
    assert_eq!(node.posted().len(), 4);
    assert_eq!(node.posted().last(), Some(&taken("lab")));
}
