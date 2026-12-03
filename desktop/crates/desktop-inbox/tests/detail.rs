mod support;

use desktop_inbox::{Detail, Inbox, Poster, RequestDetail, SHOWN_POSTS, Scope};
use serde_json::{Value, json};
use support::*;

/// A team whose one request has these posts and these fields besides.
fn team_with(posts: Vec<Value>, fields: Value) -> Value {
    let mut team = team("acme", "app", "Title", posts);
    let request = overlay(&team["view"]["requests"][0], fields);
    team["view"]["requests"] = json!([request]);
    team
}

fn opened(inbox: &Inbox) -> RequestDetail<'_> {
    let key = &inbox.visible().unwrap()[0].key;
    match inbox.data().unwrap().detail(key) {
        Some(Detail::Request(detail)) => detail,
        other => panic!("not a request: {other:?}"),
    }
}

fn posts(count: usize) -> Vec<Value> {
    (0..count)
        .map(|index| post(&format!("post {index}"), None))
        .collect()
}

#[test]
fn posts_are_the_newest_first_with_the_owners_own_said_as_theirs() {
    let inbox = loaded(vec![team_with(
        vec![
            overlay(&post("first", None), json!({"from": "lead"})),
            overlay(
                &post("mine", Some("alice")),
                json!({"from": "some-runtime-name"}),
            ),
            overlay(&post("last", None), json!({"from": "nobody-in-the-team"})),
        ],
        json!({}),
    )]);
    let detail = opened(&inbox);
    let said: Vec<_> = detail
        .posts
        .iter()
        .map(|post| (&post.poster, post.text))
        .collect();
    assert_eq!(
        said,
        [
            (&Poster::Named("nobody-in-the-team".into()), "last"),
            (&Poster::Viewer, "mine"),
            (&Poster::Named("Shared author".into()), "first"),
        ]
    );
}

#[test]
fn a_chosen_option_is_said_by_its_text_or_else_its_key() {
    let inbox = loaded(vec![team_with(
        vec![
            overlay(&post("", None), json!({"choice": "yes"})),
            overlay(&post("", None), json!({"choice": "gone"})),
            post("no choice", None),
        ],
        json!({"options": [{"key": "yes", "text": "Ship it", "isRecommended": true}]}),
    )]);
    let choices: Vec<_> = opened(&inbox)
        .posts
        .iter()
        .map(|post| post.choice)
        .collect();
    assert_eq!(choices, [None, Some("gone"), Some("Ship it")]);
}

#[test]
fn the_newest_six_posts_show_and_the_older_ones_fold() {
    let long = loaded(vec![team_with(posts(SHOWN_POSTS + 2), json!({}))]);
    let detail = opened(&long);
    assert!(detail.is_long());
    let (shown, folded) = detail.shown_posts(false);
    assert_eq!((shown.len(), folded), (SHOWN_POSTS, 2));
    assert_eq!(shown[0].text, "post 7", "the newest first");
    let (shown, folded) = detail.shown_posts(true);
    assert_eq!((shown.len(), folded), (SHOWN_POSTS + 2, 0));

    let short = loaded(vec![team_with(posts(SHOWN_POSTS), json!({}))]);
    let detail = opened(&short);
    assert!(!detail.is_long());
    assert_eq!(detail.shown_posts(false).1, 0);
}

#[test]
fn the_place_names_the_org_only_when_the_account_has_several() {
    let one = loaded(vec![team("acme", "app", "Title", vec![])]);
    assert_eq!(opened(&one).place, "Shared team");
    let two = loaded(vec![
        team("acme", "app", "Title", vec![]),
        team("other", "web", "Title", vec![]),
    ]);
    assert_eq!(opened(&two).place, "Shared org / Shared team");
}

#[test]
fn only_people_of_the_team_count_as_blocked() {
    let inbox = loaded(vec![team_with(
        vec![],
        json!({"blocks": ["lead", "backend", "not-a-person"]}),
    )]);
    assert_eq!(opened(&inbox).blocked, 2);
}

#[test]
fn a_held_change_opens_as_itself_and_an_unlisted_key_opens_nothing() {
    let teams = vec![team("acme", "app", "Title", vec![])];
    let me = overlay(
        &me_for(&teams),
        json!({"rootChanges": fixture("me-root-changes.json")["rootChanges"]}),
    );
    let inbox = complete(&Inbox::new(account()), read(me, teams).unwrap());
    let rows = inbox.visible().unwrap();
    let change = rows
        .iter()
        .find(|row| matches!(row.content, desktop_inbox::Content::RootChange(_)))
        .unwrap();
    let data = inbox.data().unwrap();
    assert!(matches!(
        data.detail(&change.key),
        Some(Detail::RootChange(detail)) if detail.change.id == change.title().replace("Signature ", "")
    ));

    let other = loaded(vec![team("other", "web", "Title", vec![])]);
    let elsewhere = other.visible().unwrap()[0].key.clone();
    assert!(data.detail(&elsewhere).is_none());
}

#[test]
fn the_place_tag_narrows_to_the_team_in_place_of_its_org_and_back() {
    let inbox = loaded(vec![
        team("acme", "app", "Title", vec![]),
        team("other", "web", "Title", vec![]),
    ]);
    let rows = inbox.visible().unwrap();
    let team_of = |index: usize| match &rows[index].key {
        desktop_inbox::ItemKey::Request { team, .. } => team.clone(),
        other => panic!("not a request: {other:?}"),
    };
    let (here, elsewhere) = (team_of(0), team_of(1));
    let start = desktop_inbox::Filters::default()
        .toggle_scope(Scope::Org(here.org.clone()))
        .toggle_scope(Scope::Org(elsewhere.org.clone()));
    let narrowed = start.toggle_only_team(&here);
    assert_eq!(
        narrowed.scopes().iter().cloned().collect::<Vec<_>>(),
        [Scope::Org(elsewhere.org.clone()), Scope::Team(here.clone())]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    let back = narrowed.toggle_only_team(&here);
    assert_eq!(
        back.scopes().iter().cloned().collect::<Vec<_>>(),
        [Scope::Org(elsewhere.org)]
    );
}

#[test]
fn a_poster_name_with_a_reordering_character_is_said_with_a_question_mark() {
    let inbox = loaded(vec![team_with(
        vec![overlay(&post("hi", None), json!({"from": "ali\u{202E}ce"}))],
        json!({}),
    )]);
    assert_eq!(
        opened(&inbox).posts[0].poster,
        Poster::Named("ali?ce".into())
    );
}
