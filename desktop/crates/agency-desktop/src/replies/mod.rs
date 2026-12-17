//! The notification of an agent's reply, while the app is signed in: the conversations that await a reply are read
//! every few seconds, the list that says which every few rounds, and a reply that was not there before is told as a
//! notification of the system, unless its conversation is the one on the screen. What `desktop_talk::reply_notice`
//! says is what is shown; this module only reads and hands it over.
#[cfg(test)]
mod tests;

use crate::talk::{ConversationOpener, TalkRead};
use desktop_client::{Result, talk::ConversationList};
use desktop_notify::Notifier;
use desktop_talk::{
    AWAITING_INTERVAL, NewReply, Place, ReplyReadings, conversations_ended, conversations_to_read,
    reply_notice,
};
use desktop_words::Words;
use gpui::{App, AsyncApp, Context, Task};
use std::sync::Arc;

/// One read of `/api/me`, for whether the node keeps titles off notifications (`hidesTitles`).
pub type HidesTitles = Arc<dyn Fn() -> Result<bool> + Send + Sync>;

/// The conversation the person has in front of them, if any.
pub type OnScreen = Box<dyn Fn(&App) -> Option<Place>>;

/// The list of agents is read once in this many rounds, as the web reads it every 15 seconds.
const LIST_EVERY: u32 = 5;

/// What the watch reads with and tells through.
pub struct Sources {
    pub talk: TalkRead,
    pub opener: ConversationOpener,
    pub hides_titles: HidesTitles,
    pub notifier: Arc<dyn Notifier>,
}

/// Reads for new replies while it lives; dropping it stops the reads.
pub struct ReplyWatch {
    on_screen: OnScreen,
    _task: Task<()>,
}

/// What the rounds keep between them.
#[derive(Default)]
struct Rounds {
    readings: ReplyReadings,
    list: Option<ConversationList>,
    /// The conversations that stopped awaiting a reply since the list before: each is read once more.
    ended: Vec<Place>,
    count: u32,
}

impl ReplyWatch {
    pub fn new(
        sources: Sources,
        on_screen: OnScreen,
        words: Words,
        cx: &mut Context<Self>,
    ) -> Self {
        let task = cx.spawn(async move |this, cx| {
            let mut rounds = Rounds::default();
            loop {
                let Ok(on_screen) = this.update(cx, |this, cx| (this.on_screen)(cx)) else {
                    return;
                };
                rounds = round(rounds, &sources, on_screen.as_ref(), words, cx).await;
                cx.background_executor().timer(AWAITING_INTERVAL).await;
            }
        });
        Self {
            on_screen,
            _task: task,
        }
    }
}

/// One round: the list when it is due, then each conversation to read, then the notification of what is new.
async fn round(
    rounds: Rounds,
    sources: &Sources,
    on_screen: Option<&Place>,
    words: Words,
    cx: &mut AsyncApp,
) -> Rounds {
    let Rounds {
        mut readings,
        mut list,
        mut ended,
        count,
    } = rounds;
    if count.is_multiple_of(LIST_EVERY) {
        let read = sources.talk.clone();
        // A list that cannot be read keeps the one before: a failed read tells nothing.
        if let Ok(Some(now)) = cx.background_executor().spawn(async move { read() }).await {
            ended.extend(conversations_ended(list.as_ref(), &now));
            list = Some(now);
        }
    }
    let mut fresh: Vec<NewReply> = Vec::new();
    if let Some(list) = &list {
        for place in conversations_to_read(list, on_screen, &ended) {
            let read = (sources.opener)(place);
            if let Ok(Some(conversation)) =
                cx.background_executor().spawn(async move { read() }).await
            {
                let (next, new) = readings.read(&conversation);
                readings = next;
                fresh.extend(new);
            }
        }
    }
    tell(&fresh, sources, on_screen, words, cx).await;
    Rounds {
        readings,
        list,
        ended: Vec::new(),
        count: count.wrapping_add(1),
    }
}

/// Shows the notification of `fresh`, if it says anything. A node whose `/api/me` cannot be read is taken to hide
/// titles: a label leaves the app only when the node has said it may.
async fn tell(
    fresh: &[NewReply],
    sources: &Sources,
    on_screen: Option<&Place>,
    words: Words,
    cx: &mut AsyncApp,
) {
    if fresh.is_empty() {
        return;
    }
    let hides_titles = sources.hides_titles.clone();
    let is_title_shown = cx
        .background_executor()
        .spawn(async move { hides_titles() })
        .await
        .is_ok_and(|hides| !hides);
    let Some(notice) = reply_notice(fresh, on_screen, is_title_shown, words) else {
        return;
    };
    let notifier = sources.notifier.clone();
    // A system that does not show it has nothing to tell back: the reply is in its conversation either way.
    let _ = cx
        .background_executor()
        .spawn(async move { notifier.show(notice.title, &notice.body) })
        .await;
}
