//! What the signed-in pages read and write with: the inbox, the agents to talk to, one conversation for the place it is
//! asked for, and the post of a message. Each is made with the kept sign-in, and says so when it is gone.
use crate::{
    inbox::Read,
    replies::HidesTitles,
    talk::{ConversationOpener, ConversationRead, PostMessage, PostOpener, TalkRead},
};
use desktop_client::{
    ClientIdentity, NodeOrigin,
    signin::{TokenKey, TokenStore},
};
use desktop_inbox::{
    post_message_signed_in, read_conversation_signed_in, read_me_signed_in, read_signed_in,
    read_talk_signed_in,
};
use desktop_talk::Place;
use std::sync::Arc;

pub struct SignedInReads {
    pub inbox: Read,
    pub talk: TalkRead,
    pub opener: ConversationOpener,
    pub post: PostOpener,
    pub hides_titles: HidesTitles,
}

fn identity() -> desktop_client::Result<ClientIdentity> {
    ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)
}

pub fn signed_in_reads(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
) -> SignedInReads {
    let (inbox_origin, inbox_store, inbox_key) = (origin.clone(), store.clone(), key.clone());
    let inbox: Read = Arc::new(move || {
        read_signed_in(&inbox_origin, inbox_store.clone(), &inbox_key, identity()?)
    });
    let (talk_origin, talk_store, talk_key) = (origin.clone(), store.clone(), key.clone());
    let talk: TalkRead = Arc::new(move || {
        read_talk_signed_in(&talk_origin, talk_store.clone(), &talk_key, identity()?)
    });
    let (me_origin, me_store, me_key) = (origin.clone(), store.clone(), key.clone());
    let hides_titles: HidesTitles = Arc::new(move || {
        read_me_signed_in(&me_origin, me_store.clone(), &me_key, identity()?)
            .map(|me| me.hides_titles)
    });
    SignedInReads {
        inbox,
        hides_titles,
        talk,
        opener: conversation_opener(origin, store, key),
        post: post_opener(origin, store, key),
    }
}

fn conversation_opener(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
) -> ConversationOpener {
    let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
    Arc::new(move |place: Place| {
        let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
        let read: ConversationRead = Arc::new(move || {
            read_conversation_signed_in(
                &origin,
                store.clone(),
                &key,
                identity()?,
                (&place.org, &place.team, &place.talk_with),
            )
        });
        read
    })
}

/// The post of the messages of one conversation's team. An identity that cannot be made is no answer of the node's.
fn post_opener(origin: &NodeOrigin, store: &Arc<dyn TokenStore>, key: &TokenKey) -> PostOpener {
    let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
    Arc::new(move |place: &Place| {
        let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
        let (org, team) = (place.org.clone(), place.team.clone());
        let post: PostMessage = Arc::new(move |body: &[u8]| {
            post_message_signed_in(
                &origin,
                store.clone(),
                &key,
                identity()?,
                (&org, &team),
                body,
            )
        });
        post
    })
}
