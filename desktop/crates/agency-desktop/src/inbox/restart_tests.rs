//! A decision with no final answer is there again after the app starts again: its box shows what was signed and sends
//! the same envelope, and its file goes with the answer.
use super::decide_tests::{Rig, can_sign, decision, draft, focus_note, open_first, press};
use super::tests::{Harness, Node, start};
use super::{InboxView, Read};
use desktop_client::{ClientIdentity, ReadClient};
use desktop_decide::{KeptStore, SendFailure};
use desktop_inbox::AccountKey;
use desktop_keybook::FileKeptStore;
use desktop_words::Words;
use gpui::{AppContext, TestAppContext};
use gpui_component::Root;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::AtomicUsize};

const ORIGIN: &str = "http://127.0.0.1:4711";

struct Directory(PathBuf);

impl Directory {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("agency-restart-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        Self(path)
    }

    fn store(&self) -> FileKeptStore {
        FileKeptStore::of(&self.0.join("kept"), ORIGIN, "alice")
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// The signed-in inbox of an app that starts now, with `directory` as the app's own.
fn started<'a>(cx: &'a mut TestAppContext, directory: &Path) -> Harness<'a> {
    let answer = Arc::new(Mutex::new(decision("one")));
    let calls = Arc::new(AtomicUsize::new(0));
    let read: Read = {
        let answer = answer.clone();
        Arc::new(move || {
            let node = Node(answer.lock().unwrap().clone());
            ReadClient::new(node, ClientIdentity::current("0.1.0", None)?).inbox()
        })
    };
    let account = AccountKey::new(ORIGIN, "alice").unwrap();
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let inbox = cx.new(|cx| {
            let directory = Some(directory.to_owned());
            InboxView::signed_in_at(directory, account.clone(), read, Words::English, window, cx)
        });
        view = Some(inbox.clone());
        Root::new(inbox, window, cx)
    });
    Harness {
        account,
        view: view.unwrap(),
        visual,
        answer,
        calls,
    }
}

/// An app that signed a decision whose post was not answered, and then ended.
fn decided_and_ended(cx: &mut TestAppContext, directory: &Directory) {
    let mut app = start(cx, Words::English, decision("one"));
    let store = Arc::new(directory.store());
    app.view
        .update(&mut *app.visual, |view, _| view.use_kept_store(store));
    let rig: Rig = can_sign(&mut app);
    open_first(&mut app);
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    press(&mut app, "1");
    focus_note(&mut app);
    app.visual.simulate_input("why");
    app.visual.run_until_parked();
    press(&mut app, "ctrl-enter");
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(directory.store().load(), rig.node.lock().unwrap().taken);
}

#[gpui::test]
fn after_a_restart_the_same_envelope_is_sent_again_and_its_file_goes(cx: &mut TestAppContext) {
    let directory = Directory::new("again");
    decided_and_ended(cx, &directory);
    let kept = directory.store().load();
    assert_eq!(kept.len(), 1);

    let mut app = started(cx, &directory.0);
    let rig = can_sign(&mut app);
    open_first(&mut app);
    assert!(app.shows("decide-kept"));
    assert_eq!(rig.node.lock().unwrap().taken, [], "nothing goes by itself");
    app.click("decide-send-again");
    assert_eq!(rig.node.lock().unwrap().taken, kept);
    assert_eq!(rig.key.lock().unwrap().asked, 0, "the key is not asked");
    assert!(directory.store().load().is_empty());
}

/// Another process of the app: the request is open and written in before the file is seen.
#[gpui::test]
fn a_decision_found_on_disk_takes_an_open_box_and_the_words_typed_there_come_back(
    cx: &mut TestAppContext,
) {
    let directory = Directory::new("open");
    decided_and_ended(cx, &directory);
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    focus_note(&mut app);
    app.visual.simulate_input("more");
    app.visual.run_until_parked();
    let store = Arc::new(directory.store());
    app.view.update(&mut *app.visual, |view, cx| {
        view.use_kept_store(store);
        view.refresh(cx);
    });
    app.visual.run_until_parked();
    assert!(app.shows("decide-kept"));
    rig.node.lock().unwrap().answer = Err(SendFailure::Refused);
    app.click("decide-send-again");
    assert_eq!(draft(&mut app).text, "why\n\nmore");
    let shown = app.view.read_with(&*app.visual, |view, cx| {
        view.note.read(cx).value().to_string()
    });
    assert_eq!(shown, "why\n\nmore");
}

#[gpui::test]
fn a_refusal_after_a_restart_drops_the_file_too(cx: &mut TestAppContext) {
    let directory = Directory::new("refused");
    decided_and_ended(cx, &directory);
    let mut app = started(cx, &directory.0);
    let rig = can_sign(&mut app);
    rig.node.lock().unwrap().answer = Err(SendFailure::Refused);
    open_first(&mut app);
    app.click("decide-send-again");
    assert!(directory.store().load().is_empty());
    assert!(app.shows("decide-box") && !app.shows("decide-kept"));
}
