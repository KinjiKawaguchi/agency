//! The chat whose last message cannot go again, for hosted captures (`capture_ended`).
use super::{ComposerView, TalkSigning, TalkView};
use crate::capture_ended::until;
use desktop_decide::Listing;
use desktop_talk::{Access, Place};
use gpui::{Context, Entity, Window};

impl TalkView {
    /// Opens the first conversation of the list, sends `text` there, and once the post got no answer signs with the key of
    /// `next` in the place of the first, as the list that comes with it says.
    pub(crate) fn show_ended(
        &mut self,
        text: &'static str,
        (next, listing): (TalkSigning, Listing),
        is_why_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            until(&this, cx, |view| {
                matches!(view.talk.access(), Access::Available(_))
            })
            .await?;
            let composer = this
                .update_in(cx, |view, window, cx| view.write_to_first(text, window, cx))
                .ok()??;
            until(&composer.downgrade(), cx, ComposerView::has_no_answer).await?;
            this.update_in(cx, |view, _, cx| {
                view.set_signing(next, None, cx);
                view.resend_where_listed(&listing, cx);
                if is_why_open {
                    composer.update(cx, |composer, cx| composer.open_why(cx));
                }
            })
            .ok()
        })
        .detach();
    }

    fn write_to_first(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ComposerView>> {
        let Access::Available(list) = self.talk.access() else {
            return None;
        };
        let agent = list.agents.first()?;
        let (place, label) = (Place::of(agent), agent.label.clone());
        self.open_conversation(place.clone(), label, window, cx);
        let composer = self.composers.get(&place)?.clone();
        composer.update(cx, |composer, cx| composer.write_and_send(text, window, cx));
        Some(composer)
    }
}
