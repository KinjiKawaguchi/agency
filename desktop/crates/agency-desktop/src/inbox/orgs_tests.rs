//! The decide box while the app signs with an old key, for the orgs that list it alone: a request of any other org shows the app
//! as not added and nothing is signed or posted there, and what was written stays. Once another key signs, what the old one signed
//! goes again only to an org that still lists it.
use super::InboxView;
use super::confirm::{Ready, Signing};
use super::confirm_tests::{asked, confirming, taken};
use super::decide_tests::{draft, first_key, key_of, signer, signer_of, stage};
use super::tests::Harness;
use crate::pair::{AddThisApp, SignsFor};
use agency_proto::{EnvelopeId, Id};
use desktop_decide::{
    ListedOrg, Listing, NoDocument, Notice, Outcome, SendFailure, SendKind, Stage,
};
use gpui::{Context, TestAppContext};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// The org of the request in these tests is acme.
fn only(orgs: &[&str]) -> SignsFor {
    SignsFor::Only(orgs.iter().map(|org| Id::parse(org).unwrap()).collect())
}

fn sign_only_for(app: &mut Harness<'_>, orgs: &[&str]) {
    app.view.update(&mut *app.visual, |view, cx| {
        view.sign_only_for(only(orgs), cx);
    });
    app.visual.run_until_parked();
}

#[test]
fn a_key_signs_for_every_org_or_for_the_ones_named_alone() {
    assert!(SignsFor::default().includes("acme"));
    assert!(only(&["lab", "acme"]).includes("acme"));
    assert!(!only(&["lab"]).includes("acme"));
    assert!(!SignsFor::Only(BTreeSet::new()).includes("acme"));
}

#[gpui::test]
fn a_request_of_an_org_the_key_does_not_sign_for_shows_the_app_as_not_added(
    cx: &mut TestAppContext,
) {
    let (mut app, rig) = confirming(cx, "because");
    sign_only_for(&mut app, &["acme"]);
    assert!(
        matches!(stage(&mut app), Stage::Confirming(_)),
        "acme lists the key: nothing changes for its request"
    );
    sign_only_for(&mut app, &["lab"]);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert!(app.shows("decide-not-added") && app.shows("decide-add"));
    assert!(!app.shows("decide-primary") && !app.shows("confirm-sheet"));
    app.view.update(&mut *app.visual, |view, cx| {
        view.send(SendKind::Decide, cx);
        view.confirm_send(cx);
    });
    app.visual.run_until_parked();
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!((asked(&rig), taken(&rig)), (0, 0));
    assert_eq!(draft(&mut app).text, "because");
    let pages = Arc::new(Mutex::new(Vec::new()));
    let kept = pages.clone();
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, add: &AddThisApp, _| {
            kept.lock().unwrap().push(add.refused_by.clone());
        })
        .detach();
    });
    app.click("decide-add");
    assert_eq!(
        *pages.lock().unwrap(),
        [Some(Id::parse("acme").unwrap())],
        "the page is wanted for that org"
    );
    sign_only_for(&mut app, &["acme"]);
    assert!(app.shows("decide-primary") && !app.shows("decide-not-added"));
    app.click("decide-primary");
    app.click("confirm-send");
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
}

/// The org is found to have removed the key while the person is asked for the signature.
#[gpui::test]
fn a_signature_that_comes_after_the_org_removed_the_key_is_not_posted(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    app.view.update(&mut *app.visual, |view, cx| {
        view.confirm_send(cx);
        view.sign_only_for(only(&["lab"]), cx);
    });
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 0);
    let notice = Some(Notice::NoDocument(NoDocument::Cancelled));
    assert_eq!(stage(&mut app), Stage::Reviewing { notice });
    assert_eq!(draft(&mut app).text, "because");
}

#[gpui::test]
fn a_decision_kept_for_an_org_the_key_does_not_sign_for_stays_and_is_not_posted(
    cx: &mut TestAppContext,
) {
    let (mut app, rig) = confirming(cx, "because");
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    app.click("confirm-send");
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    assert!(app.shows("decide-send-again"));
    sign_only_for(&mut app, &["lab"]);
    assert!(app.shows("decide-kept") && app.shows("decide-not-added"));
    assert!(!app.shows("decide-send-again"));
    app.view
        .update(&mut *app.visual, |view, cx| view.send_again(cx));
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 1);
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    let ready = app
        .view
        .read_with(&*app.visual, |view, _| view.signing().clone());
    assert!(matches!(ready, Signing::Ready(_)));
    app.view
        .update(&mut *app.visual, |view, cx| view.set_signing(ready, cx));
    rig.node.lock().unwrap().answer = Ok(());
    app.click("decide-send-again");
    assert_eq!((asked(&rig), taken(&rig)), (1, 2));
}

/// The box signs with the key of another device from now on.
pub(super) fn sign_with_another_key(view: &mut InboxView, cx: &mut Context<InboxView>) {
    let Signing::Ready(ready) = view.signing().clone() else {
        panic!("the box signs");
    };
    let another = Ready {
        signer: signer_of(7),
        provider: key_of(7),
        ..*ready
    };
    view.set_signing(Signing::Ready(Box::new(another)), cx);
}

/// The node's list, where `org` alone has a device, the one of the first key.
pub(super) fn listed_in(org: &str) -> Listing {
    Listing {
        orgs: vec![ListedOrg {
            org: Id::parse(org).unwrap(),
            keys: vec![signer().key],
            labels: Vec::new(),
        }],
        ..Listing::default()
    }
}

#[gpui::test]
fn a_signature_that_comes_after_another_key_took_over_is_not_posted(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    app.view.update(&mut *app.visual, |view, cx| {
        view.confirm_send(cx);
        sign_with_another_key(view, cx);
    });
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 0);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(draft(&mut app).text, "because");
}

#[gpui::test]
fn a_confirmation_is_closed_by_another_key_and_not_by_the_same_one(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    app.view.update(&mut *app.visual, |view, cx| {
        let same = view.signing().clone();
        view.set_signing(same, cx);
    });
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    app.view.update(&mut *app.visual, sign_with_another_key);
    app.visual.run_until_parked();
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!((asked(&rig), taken(&rig)), (0, 0));
}

/// A kept decision is sent again only where the key that signed it is still listed, whatever asks for it.
#[gpui::test]
fn a_kept_decision_of_an_earlier_key_goes_again_only_to_an_org_that_lists_that_key(
    cx: &mut TestAppContext,
) {
    let (mut app, rig) = confirming(cx, "because");
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    app.click("confirm-send");
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    app.view.update(&mut *app.visual, sign_with_another_key);
    for listing in [None, Some(listed_in("lab"))] {
        let is_listing_read = listing.is_some();
        if let Some(listing) = listing {
            app.view.update(&mut *app.visual, |view, cx| {
                view.resend_where_listed(listing, cx)
            });
        }
        app.view
            .update(&mut *app.visual, |view, cx| view.send_again(cx));
        app.visual.run_until_parked();
        assert_eq!(taken(&rig), 1);
        assert!(matches!(stage(&mut app), Stage::Kept(_)));
        assert!(app.shows("decide-kept"));
        assert_eq!(app.shows("decide-ended"), is_listing_read);
        assert_eq!(app.shows("decide-send-again"), !is_listing_read);
    }
    app.view.update(&mut *app.visual, |view, cx| {
        view.resend_where_listed(listed_in("acme"), cx);
    });
    app.click("decide-send-again");
    assert_eq!((asked(&rig), taken(&rig)), (1, 2));
    // The list is the one of the key that took over then, and says nothing once the next one did.
    app.view.update(&mut *app.visual, |view, cx| {
        sign_with_another_key(view, cx);
        view.send_again(cx);
    });
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 2);
}

/// What the box is to ask the key for once the person confirms: the envelope, and what signs it.
fn about_to_ask(app: &mut Harness<'_>) -> (EnvelopeId, Ready) {
    let Stage::Confirming(prepared) = stage(app) else {
        panic!("a confirmation is open");
    };
    let signing = app
        .view
        .read_with(&*app.visual, |view, _| view.signing().clone());
    let Signing::Ready(ready) = signing else {
        panic!("the box signs");
    };
    (prepared.envelope().id.clone(), *ready)
}

/// The key asked first, whose prompt stayed open, is answered while the decision that the next key signed is kept.
#[gpui::test]
fn a_late_answer_of_an_earlier_key_sends_no_kept_decision_again(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    let (asked_first, first) = about_to_ask(&mut app);
    app.view.update(&mut *app.visual, sign_with_another_key);
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    app.click("decide-primary");
    app.click("confirm-send");
    assert_eq!(taken(&rig), 1);
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    let key = first_key(&mut app);
    app.view.update(&mut *app.visual, |view, cx| {
        view.signed(&key, &asked_first, Outcome::Cancelled, &first, cx);
    });
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 1, "nobody pressed send again");
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
}

/// The prompt that stayed open is answered while the person is asked for the next signature, by another key or by the same one.
#[gpui::test]
fn a_late_answer_to_an_earlier_ask_leaves_the_next_one_waiting(cx: &mut TestAppContext) {
    for is_another_key in [true, false] {
        let (mut app, rig) = confirming(cx, "because");
        let (asked_first, first) = about_to_ask(&mut app);
        app.view.update(&mut *app.visual, |view, cx| {
            if is_another_key {
                sign_with_another_key(view, cx);
            } else {
                view.sign_only_for(only(&["lab"]), cx);
                view.sign_only_for(only(&["acme"]), cx);
            }
        });
        app.click("decide-primary");
        let key = first_key(&mut app);
        app.view.update(&mut *app.visual, |view, cx| {
            view.confirm_send(cx);
            view.signed(&key, &asked_first, Outcome::Cancelled, &first, cx);
        });
        assert!(matches!(stage(&mut app), Stage::AwaitingPresence { .. }));
        app.visual.run_until_parked();
        assert_eq!(taken(&rig), 1, "another key: {is_another_key}");
        assert!(matches!(stage(&mut app), Stage::Sent { .. }));
    }
}
