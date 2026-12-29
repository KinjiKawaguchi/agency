//! What the talk page writes with: the key that signs a message, the post that takes it to the home node, and the boxes
//! that were opened, which stay while the page lives so that a send under way ends where it was begun.
use super::{
    TalkView,
    send::{ComposerView, Drafts, Parts, PostMessage, Sources, Speech, TalkSigning},
};
use crate::pair::{SigningLost, SignsFor};
use desktop_client::talk::Custody;
use desktop_decide::Listing;
use desktop_talk::{Access, Place, custody_note};
use gpui::{AppContext, Context, Entity, Window};
use std::sync::Arc;

/// The post of one conversation's messages, made for its place.
pub type PostOpener = Arc<dyn Fn(&Place) -> PostMessage + Send + Sync>;

/// How the app writes to agents.
#[derive(Clone)]
pub struct Writes {
    pub signing: TalkSigning,
    /// The orgs that `signing` signs for.
    pub signs_for: SignsFor,
    pub post: PostOpener,
    pub sources: Sources,
    /// The words in the boxes, kept for as long as the app runs.
    pub drafts: Drafts,
    /// The system's recognizer, for voice input in every box; none where the system has none.
    pub speech: Option<Speech>,
}

impl Writes {
    /// No key to sign with: the page says so where the box would be.
    pub fn unavailable(post: PostOpener, drafts: Drafts) -> Self {
        Self {
            signing: TalkSigning::Unavailable,
            signs_for: SignsFor::default(),
            post,
            sources: Sources::system(),
            drafts,
            speech: None,
        }
    }

    /// Voice input with `speech`, or none.
    pub fn with_speech(self, speech: Option<Speech>) -> Self {
        Self { speech, ..self }
    }
}

/// Where this app's key is kept: in the hardware of the machine, as the provider the app signs with is qualified for.
const OWN_CUSTODY: Custody = Custody::Hardware;

impl TalkView {
    #[cfg(test)]
    pub(crate) fn signing(&self) -> &TalkSigning {
        &self.writes.signing
    }

    /// The box of the conversation at `place`, when one was opened.
    #[cfg(test)]
    pub(crate) fn composer_at(&self, place: &Place) -> Option<Entity<ComposerView>> {
        self.composers.get(place).cloned()
    }

    /// What every box signs with from now on, and the post that takes it to the home node when it is another: the boxes
    /// opened before too, whose words stay.
    pub(crate) fn set_signing(
        &mut self,
        signing: TalkSigning,
        post: Option<PostOpener>,
        cx: &mut Context<Self>,
    ) {
        let post = post.unwrap_or_else(|| self.writes.post.clone());
        self.writes = Writes {
            signing: signing.clone(),
            signs_for: SignsFor::EveryOrg,
            post: post.clone(),
            ..self.writes.clone()
        };
        for (place, composer) in &self.composers {
            let post = post(place);
            composer.update(cx, |composer, cx| {
                composer.set_signing(signing.clone(), post, cx);
            });
        }
        cx.notify();
    }

    /// The node's list that said the key is added: a message that an earlier key signed, and whose answer never came, may be
    /// sent again to an org that lists that key there.
    pub(crate) fn resend_where_listed(&self, listing: &Listing, cx: &mut Context<Self>) {
        for composer in self.composers.values() {
            composer.update(cx, |composer, cx| composer.resend_where_listed(listing, cx));
        }
    }

    /// The orgs the boxes sign for with the key they have: the box of a conversation in any other says that the app is not
    /// added, and posts nothing that the key was asked to sign there. One whose org is as it was is left alone, with what it says
    /// of its last send.
    pub(crate) fn sign_only_for(&mut self, signs_for: SignsFor, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.writes.signs_for, signs_for);
        for (place, composer) in &self.composers {
            if before.includes(&place.org) == self.writes.signs_for.includes(&place.org) {
                continue;
            }
            let (signing, post) = (self.signing_at(place), (self.writes.post)(place));
            composer.update(cx, |composer, cx| {
                composer.stop_asking();
                composer.set_signing(signing, post, cx);
            });
        }
    }

    /// What the box of the conversation at `place` signs with.
    fn signing_at(&self, place: &Place) -> TalkSigning {
        match &self.writes.signing {
            TalkSigning::Ready(_) if !self.writes.signs_for.includes(&place.org) => {
                TalkSigning::NotAdded
            }
            signing => signing.clone(),
        }
    }

    /// The box for the conversation at `place`: the one opened before, or a new one with what the list says of the team's
    /// custody.
    pub(super) fn composer_for(
        &mut self,
        place: &Place,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ComposerView> {
        if let Some(composer) = self.composers.get(place) {
            return composer.clone();
        }
        let custody = match self.talk.access() {
            Access::Available(list) => custody_note(
                list.agents.iter().find(|agent| Place::of(agent) == *place),
                OWN_CUSTODY,
            ),
            _ => None,
        };
        let parts = Parts {
            place: place.clone(),
            label: label.to_owned(),
            signing: self.signing_at(place),
            post: (self.writes.post)(place),
            custody,
            sources: self.writes.sources,
            drafts: self.writes.drafts.clone(),
            speech: self.writes.speech.clone(),
        };
        let words = self.words;
        let composer = cx.new(|cx| ComposerView::new(parts, words, window, cx));
        // Heard from the box itself, which outlives its conversation's page: a send may end after the person left it.
        cx.subscribe(&composer, |_, _, lost: &SigningLost, cx| {
            cx.emit(lost.clone())
        })
        .detach();
        self.composers.insert(place.clone(), composer.clone());
        composer
    }

    /// The box of the open conversation stops listening: the person left it, or the page.
    pub(super) fn stop_listening(&self, cx: &mut Context<Self>) {
        let open = self.open.as_ref().map(|(place, _, _)| place);
        if let Some(composer) = open.and_then(|place| self.composers.get(place)) {
            composer.update(cx, |composer, cx| composer.stop_voice(cx));
        }
    }
}
