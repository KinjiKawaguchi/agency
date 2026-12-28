//! The inbox with a decision that cannot go again, for hosted captures (`capture_ended`).
use super::{InboxView, confirm::Signing};
use crate::capture_ended::until;
use desktop_decide::{Draft, Listing, SendKind, Stage};
use gpui::{Context, Window};

impl InboxView {
    /// Reads the inbox, opens the first request, sends its first option with `note`, and once the post got no answer signs with the key of
    /// `next` in the place of the first, as the list that comes with it says.
    pub(crate) fn show_ended(
        &mut self,
        note: &'static str,
        (next, listing): (Signing, Listing),
        is_why_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh(cx);
        cx.spawn_in(window, async move |this, cx| {
            until(&this, cx, |view| view.inbox.data().is_some()).await?;
            this.update_in(cx, |view, window, cx| view.decide_first(note, window, cx))
                .ok()?;
            until(&this, cx, Self::has_kept).await?;
            this.update_in(cx, |view, _, cx| {
                view.set_signing(next, cx);
                view.resend_where_listed(listing, cx);
                if is_why_open {
                    view.press_why(cx);
                }
            })
            .ok()
        })
        .detach();
    }

    fn decide_first(&mut self, note: &str, window: &mut Window, cx: &mut Context<Self>) {
        let first = self
            .inbox
            .visible()
            .and_then(|rows| rows.first().map(|row| row.key.clone()));
        let Some(key) = first else {
            return;
        };
        self.open_item(&key, window, cx);
        let choice = self
            .request_detail(&key)
            .and_then(|detail| detail.request.options.first())
            .map(|option| option.key.clone());
        let written = Draft {
            choice,
            text: note.to_owned(),
        };
        let decisions = self.decisions.step(&key, |deciding| deciding.edit(written));
        self.take_decisions(decisions);
        self.send(SendKind::Decide, cx);
        self.confirm_send(cx);
    }

    /// Whether the open request's decision is signed and its post got no answer.
    fn has_kept(&self) -> bool {
        self.inbox
            .selected()
            .and_then(|row| self.decisions.get(&row.key))
            .is_some_and(|deciding| matches!(deciding.stage(), Stage::Kept(_)))
    }
}
