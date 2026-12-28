//! The signed-in app's frame: the page the person is on, and the rail that leads between the inbox and talk. Talk is
//! in the rail only once the node has said it has talk for the account, so the rail never promises a page that is not
//! there; a node without talk, or one not yet heard from, shows the inbox alone.
//!
//! The page where the app asks to be added is none of the rail's: a notice in the decide box or the talk box asks for it,
//! it takes the main pane with the rail beside it, and going back (or being added) gives the pane to the page the person
//! was on. It exists only where the app has a key it may sign with, so a frame made without it never shows it.
//!
//! With that page the boxes start as "not added". Once the node lists the app's key the page gives the key up, once, and
//! the frame hands it to both boxes; without the page they keep saying that this app cannot sign. When either box finds
//! that the key signs nothing more (the store lost it), both are "not added" again. An org that does not take the device
//! leaves the key in use for the others, and only the box that was refused offers the page. The page starts again when the
//! person asks for it, and waits for the org that refused the device: until that org lists the app's key the boxes sign on with
//! the key they have. Where that key is an old one, which a new one is to replace, they sign with it only for the orgs that list
//! it; after the app was closed and opened again, the page finds the old key and hands it to the boxes the same way.
use crate::{
    inbox::{InboxView, SignInGone, WIDE_VIEWPORT, confirm::Signing},
    pair::{
        AddThisApp, Added, Back, OldKeyInUse, PairView, SignInAgain, Signers, SigningLost, SignsFor,
    },
    talk::{TalkSigning, TalkView},
};
use agency_proto::Id;
use desktop_decide::{Awaited, Listing};
use desktop_talk::{Page, pages};
use desktop_words::Words;
use gpui::{App, Div, Entity, EventEmitter, Subscription, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme, Selectable, button::*};

#[cfg(test)]
mod tests;

const RAIL_WIDTH: f32 = 128.;

pub struct FrameView {
    page: Page,
    inbox: Entity<InboxView>,
    talk: Entity<TalkView>,
    /// The page where the app asks to be added, when the app has a key it may sign with.
    add: Option<Entity<PairView>>,
    /// The person is on that page.
    is_adding: bool,
    words: Words,
    _subscriptions: Vec<Subscription>,
}

/// The page that adds the app found the sign-in gone, and the person asked to sign in again.
impl EventEmitter<SignInGone> for FrameView {}

impl FrameView {
    #[cfg(test)]
    pub(crate) fn talk(&self) -> &Entity<TalkView> {
        &self.talk
    }

    pub fn new(
        inbox: Entity<InboxView>,
        talk: Entity<TalkView>,
        add: Option<Entity<PairView>>,
        words: Words,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subscriptions = vec![
            cx.observe(&talk, |_, _, cx| cx.notify()),
            cx.subscribe(&inbox, |this, _, add: &AddThisApp, cx| {
                this.open_add(add, cx);
            }),
            cx.subscribe(&talk, |this, _, add: &AddThisApp, cx| {
                this.open_add(add, cx);
            }),
        ];
        if let Some(add) = &add {
            subscriptions.push(cx.subscribe(add, |this, _, _: &Back, cx| this.close_add(cx)));
            subscriptions.push(cx.subscribe(add, |this, add, _: &Added, cx| {
                this.sign_with_the_key_of(&add, cx);
                this.close_add(cx);
            }));
            subscriptions.push(cx.subscribe(add, |this, add, old: &OldKeyInUse, cx| {
                this.sign_with_the_old_key(&add, old, cx);
            }));
            subscriptions.push(cx.subscribe(add, |_, _, _: &SignInAgain, cx| cx.emit(SignInGone)));
            subscriptions.push(cx.subscribe(&inbox, |this, _, lost: &SigningLost, cx| {
                this.stop_signing_with(&lost.device, cx);
            }));
            subscriptions.push(cx.subscribe(&talk, |this, _, lost: &SigningLost, cx| {
                this.stop_signing_with(&lost.device, cx);
            }));
            say_not_added(&inbox, &talk, cx);
        }
        Self {
            page: Page::Inbox,
            inbox,
            talk,
            add,
            is_adding: false,
            words,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the page where the app asks to be added is the one shown.
    #[cfg(test)]
    pub(crate) fn is_adding(&self) -> bool {
        self.is_adding && self.add.is_some()
    }

    /// A notice asked for the page where the app asks to be added: it is shown when the app has one. Asked for by a box whose
    /// org did not take the device both boxes sign with, the page waits for that org.
    fn open_add(&mut self, asked: &AddThisApp, cx: &mut Context<Self>) {
        if let Some(add) = &self.add {
            let signing = self.inbox.read(cx).signing_device().cloned();
            let awaited = match (asked.refused_by.clone(), signing) {
                (Some(org), Some(signing)) => Awaited::RefusedBy { org, signing },
                (None, _) | (_, None) => Awaited::AnyOrg,
            };
            add.update(cx, |add, cx| add.start_again(awaited, cx));
            self.is_adding = true;
            cx.notify();
        }
    }

    /// A box found that the key of `device` signs nothing more: neither box signs with it, and both offer the page. An
    /// answer that comes after the app was added with another key says nothing of the new one.
    fn stop_signing_with(&self, device: &Id, cx: &mut Context<Self>) {
        if self.inbox.read(cx).signs_with(device) {
            say_not_added(&self.inbox, &self.talk, cx);
        }
    }

    /// The node lists the app's key: the page gives it up, and both boxes sign with it from now on. A page that gives none
    /// leaves the boxes as they are. What an earlier key signed goes again only to the orgs that list that key in the list that
    /// said the new one is added.
    fn sign_with_the_key_of(&self, add: &Entity<PairView>, cx: &mut Context<Self>) {
        let Some(signers) = add.update(cx, |add, _| add.take_signing()) else {
            return;
        };
        self.sign_with(signers, cx);
        if let Some(listing) = add.read(cx).added_listing().cloned() {
            self.resend_where_listed(&listing, cx);
        }
    }

    /// Both boxes know which orgs list the keys that signed before, from the node's list read for the key they sign with now.
    fn resend_where_listed(&self, listing: &Listing, cx: &mut Context<Self>) {
        self.talk
            .update(cx, |talk, cx| talk.resend_where_listed(listing, cx));
        self.inbox.update(cx, |inbox, cx| {
            inbox.resend_where_listed(listing.clone(), cx)
        });
    }

    /// The page's new key waits, and the old one is still listed: boxes that sign with no key sign with the old one, and they sign
    /// with it only for the orgs that list it. What another key signed before goes again by the same list.
    fn sign_with_the_old_key(
        &self,
        add: &Entity<PairView>,
        old: &OldKeyInUse,
        cx: &mut Context<Self>,
    ) {
        if let Some(signers) = add.update(cx, |add, _| add.take_old_signing()) {
            self.sign_with(signers, cx);
        }
        if self.inbox.read(cx).signs_with(&old.device) {
            let signs_for = SignsFor::Only(old.orgs.clone());
            self.inbox.update(cx, |inbox, cx| {
                inbox.sign_only_for(signs_for.clone(), cx);
            });
            self.talk
                .update(cx, |talk, cx| talk.sign_only_for(signs_for, cx));
            self.resend_where_listed(&old.listing, cx);
        }
    }

    /// Both boxes sign with the key of `signers` from now on.
    fn sign_with(&self, signers: Signers, cx: &mut Context<Self>) {
        self.inbox
            .update(cx, |inbox, cx| inbox.set_signing(signers.decisions, cx));
        self.talk.update(cx, |talk, cx| {
            talk.set_signing(signers.messages, Some(signers.post), cx);
        });
    }

    /// The person went back, or the app was added: the page they were on is shown again.
    fn close_add(&mut self, cx: &mut Context<Self>) {
        self.is_adding = false;
        cx.notify();
    }

    fn entries(&self, cx: &App) -> Vec<Page> {
        pages(&self.talk.read(cx).access())
    }

    /// The page the person is on, when the rail still leads there: a page that is not in the rail (talk, once the node
    /// no longer has it) gives way to the inbox.
    pub(super) fn shown_page(&self, cx: &App) -> Page {
        if self.entries(cx).contains(&self.page) {
            self.page
        } else {
            Page::Inbox
        }
    }

    #[cfg(test)]
    pub(crate) fn inbox(&self) -> &Entity<InboxView> {
        &self.inbox
    }

    /// The conversation the person has in front of them: the one open on talk, while talk is the page shown.
    pub(crate) fn conversation_on_screen(&self, cx: &App) -> Option<desktop_talk::Place> {
        let is_on_talk = !self.is_adding && self.shown_page(cx) == Page::Talk;
        is_on_talk
            .then(|| self.talk.read(cx).open_place().cloned())
            .flatten()
    }

    fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        // A page of the rail is where the person goes from the page that adds the app, too.
        if self.is_adding {
            self.is_adding = false;
            cx.notify();
        }
        if self.shown_page(cx) == page {
            return;
        }
        // An open conversation is not read while the person is on another page: the page they are on is the one drawn.
        self.talk.update(cx, |talk, cx| talk.pause_conversation(cx));
        self.page = page;
        if page == Page::Talk {
            self.talk.update(cx, |talk, cx| {
                talk.refresh(cx);
                talk.resume_conversation(cx);
            });
        }
        cx.notify();
    }

    fn label(&self, page: Page) -> &'static str {
        match page {
            Page::Inbox => self.words.nav_inbox(),
            Page::Talk => self.words.nav_talk(),
        }
    }

    fn entry(&self, page: Page, current: Page, is_wide: bool, cx: &mut Context<Self>) -> Div {
        let (id, selector, unread_selector) = match page {
            Page::Inbox => ("rail-inbox", "rail-inbox", "rail-inbox-unread"),
            Page::Talk => ("rail-talk", "rail-talk", "rail-talk-unread"),
        };
        let badge = (page == Page::Talk)
            .then(|| self.talk.read(cx).unread())
            .flatten();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            // Below the wide width the entries share the bar; beside the page each is as wide as the rail.
            .when(!is_wide, |entry| entry.flex_1())
            .child(
                Button::new(id)
                    .debug_selector(move || selector.into())
                    .flex_1()
                    .ghost()
                    .label(self.label(page))
                    .selected(page == current)
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to(page, cx))),
            )
            .when_some(badge, |entry, count| {
                entry.child(
                    div()
                        .debug_selector(move || unread_selector.into())
                        .px_1()
                        .rounded_full()
                        .bg(cx.theme().primary)
                        .text_color(cx.theme().primary_foreground)
                        .text_xs()
                        .child(count),
                )
            })
    }

    fn rail(&self, entries: &[Page], current: Page, is_wide: bool, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "rail".into())
            .flex()
            .flex_none()
            .gap_1()
            .p_2()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .when(is_wide, |rail| {
                rail.flex_col().w(px(RAIL_WIDTH)).h_full().border_r_1()
            })
            .when(!is_wide, |rail| {
                rail.flex_row().justify_around().w_full().border_t_1()
            })
            .children(
                entries
                    .iter()
                    .map(|page| self.entry(*page, current, is_wide, cx)),
            )
    }
}

/// Both boxes say that the app is not added, with the button that opens the page for it.
fn say_not_added(inbox: &Entity<InboxView>, talk: &Entity<TalkView>, cx: &mut Context<FrameView>) {
    inbox.update(cx, |inbox, cx| inbox.set_signing(Signing::NotAdded, cx));
    talk.update(cx, |talk, cx| {
        talk.set_signing(TalkSigning::NotAdded, None, cx);
    });
}

impl Render for FrameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.entries(cx);
        let current = self.shown_page(cx);
        let is_wide = window.viewport_size().width >= WIDE_VIEWPORT;
        let page = match (&self.add, self.is_adding) {
            (Some(add), true) => div().size_full().child(add.clone()),
            _ => match current {
                Page::Inbox => div().size_full().child(self.inbox.clone()),
                Page::Talk => div().size_full().child(self.talk.clone()),
            },
        };
        let content = div().flex_1().min_w_0().min_h_0().child(page);
        let rail = (entries.len() > 1).then(|| self.rail(&entries, current, is_wide, cx));
        let frame = div().size_full().flex();
        if is_wide {
            frame.flex_row().children(rail).child(content)
        } else {
            frame.flex_col().child(content).children(rail)
        }
    }
}
