//! The team's node takes a member's message for one of its agents only after its own checks, each pinned here by a
//! test that fails when its line goes: the signer is a device of the member the message names, that member is the
//! team's owner, the message is fresh (and its time is checked before its id), its id was not taken, the rate, and the
//! agent is offered by the team's runtime now. Only then is the runtime handed the message.
mod common;

use agency_core::conversations::{accept_message, MessageState, RecordEntry, MESSAGES_PER_HOUR};
use agency_core::decisions::Accepted;
use agency_core::devices::add_device;
use agency_core::ErrorKind;
use agency_proto::view::PersonStatus;
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, Signed};
use common::{alice, id, joined_bob, Running};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

static NEXT: AtomicU8 = AtomicU8::new(1);

fn agent(name: &str, kind: &str, talk_with: Option<&str>) -> PersonStatus {
    let mut person: PersonStatus = serde_json::from_value(serde_json::json!({
        "id": name, "label": name, "kind": kind, "role": "member", "state": "idle", "status": "", "holding": []
    }))
    .unwrap();
    person.talk_with = talk_with.map(str::to_owned);
    person
}

/// Alice's node with her team acme/app, her phone listed, and an agent `lead` her runtime offers.
async fn ready() -> (Running, Memory, AccountKey) {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    // The first phone is a hardware key that the account key adds, which waits for the root: the root signs it.
    add_kept(&alice, &phone, Some(agency_proto::Custody::Hardware)).await;
    let held = agency_core::pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    // A custody hold is signed only where signing asks for presence (RED-55).
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
    let mut state = memory.lock().unwrap();
    state.people = vec![
        agent("lead", "agent", Some("lead")),
        agent("carol", "human", Some("carol")),
    ];
    drop(state);
    (alice, memory, phone)
}

/// Adds a device of alice's that states `custody`, signed by her account key (her first device), as the node's terminal
/// does for a request.
async fn add_kept(alice: &Running, key: &AccountKey, custody: Option<agency_proto::Custody>) {
    let now = agency_proto::Timestamp::parse(&alice.node.now_text()).unwrap();
    let device = agency_proto::Device::new(
        key.public().device_id(),
        "Phone".into(),
        key.public(),
        now.clone(),
    );
    let device = match custody {
        Some(custody) => device.with_custody(custody),
        None => device,
    };
    let change = agency_proto::DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: agency_proto::DeviceOp::Add {
            device: Box::new(device),
        },
        at: now,
    };
    let signed = Signed::sign(
        agency_proto::Kind::Device,
        change,
        id("alice"),
        alice.node.key(),
    )
    .unwrap();
    agency_core::devices::submit_device_change(&alice.node, signed)
        .await
        .unwrap();
}

fn written(
    running: &Running,
    key: &AccountKey,
    signer: &str,
    account: &str,
    to: &str,
) -> Signed<Message> {
    let body = Message {
        id: EnvelopeId::from_bytes([NEXT.fetch_add(1, Ordering::Relaxed); 16]),
        org: id("acme"),
        team: id("app"),
        to: to.into(),
        text: "Where are we on the sign-in page?".into(),
        in_reply_to: None,
        account: id(account),
        at: running.node.now_text(),
    };
    Signed::sign(Kind::Message, body, id(signer), key).unwrap()
}

fn by_phone(alice: &Running, phone: &AccountKey, to: &str) -> Signed<Message> {
    written(
        alice,
        phone,
        phone.public().device_id().as_str(),
        "alice",
        to,
    )
}

async fn send(alice: &Running, signed: Signed<Message>) -> Result<Accepted, ErrorKind> {
    accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        signed,
        agency_core::unseen::Asker::Federation,
    )
    .await
    .map_err(|error| error.kind)
}

#[tokio::test]
async fn the_owners_message_is_handed_to_the_runtime_and_kept_as_queued() {
    let (alice, memory, phone) = ready().await;
    let signed = by_phone(&alice, &phone, "lead");
    assert_eq!(send(&alice, signed.clone()).await, Ok(Accepted::Applied));

    let handed = memory.lock().unwrap().messages.clone();
    assert_eq!(handed.len(), 1);
    assert_eq!(
        handed[0].signed, signed,
        "the message as the device signed it"
    );
    assert_eq!(handed[0].definition.body.org, id("acme"));
    assert_eq!(
        (handed[0].by.as_str(), handed[0].by_participant.as_str()),
        ("alice", "owner")
    );
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    assert!(matches!(&kept[..], [record] if record.participant == "lead"
        && matches!(record.entry, RecordEntry::Message { state: MessageState::Queued, .. })));
}

#[tokio::test]
async fn a_copy_is_handed_over_once() {
    let (alice, memory, phone) = ready().await;
    let signed = by_phone(&alice, &phone, "lead");
    assert_eq!(send(&alice, signed.clone()).await, Ok(Accepted::Applied));
    assert_eq!(send(&alice, signed).await, Ok(Accepted::Duplicate));
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}

#[tokio::test]
async fn only_the_teams_owner_writes_to_its_agents() {
    let (alice, memory, phone) = ready().await;
    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "lead")).await,
        Err(ErrorKind::Forbidden)
    );
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn another_members_device_cannot_sign_with_the_owners_account() {
    let (alice, memory, _) = ready().await;
    let bob = joined_bob(&alice).await;
    let bobs = AccountKey::generate();
    add_device(&bob.node, "Bob's phone", &bobs.public(), None)
        .await
        .unwrap();
    let forged = written(
        &alice,
        &bobs,
        bobs.public().device_id().as_str(),
        "alice",
        "lead",
    );
    assert_eq!(
        send(&alice, forged).await,
        Err(ErrorKind::NotFound),
        "refused like an unknown team"
    );
    let as_bob = written(
        &alice,
        &bobs,
        bobs.public().device_id().as_str(),
        "bob",
        "lead",
    );
    assert_eq!(
        send(&alice, as_bob).await,
        Err(ErrorKind::Forbidden),
        "bob is no owner of app"
    );
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn a_key_that_is_not_a_listed_device_is_refused_like_an_unknown_team() {
    let (alice, memory, phone) = ready().await;
    let stranger = AccountKey::generate();
    let by_stranger = written(
        &alice,
        &stranger,
        phone.public().device_id().as_str(),
        "alice",
        "lead",
    );
    assert_eq!(send(&alice, by_stranger).await, Err(ErrorKind::NotFound));
    let account_key = alice.node.key();
    let by_account = written(&alice, account_key, "alice", "alice", "lead");
    assert_eq!(
        send(&alice, by_account).await,
        Err(ErrorKind::NotFound),
        "an account key never signs a message"
    );
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn a_message_older_than_an_hour_is_refused_as_expired_even_when_its_id_was_taken() {
    let (alice, memory, phone) = ready().await;
    let signed = by_phone(&alice, &phone, "lead");
    assert_eq!(send(&alice, signed.clone()).await, Ok(Accepted::Applied));
    let later = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(61);
    alice.clock.set(&agency_proto::clock::format(later));
    assert_eq!(
        send(&alice, signed).await,
        Err(ErrorKind::BadRequest),
        "expired, never answered as received"
    );
    assert_eq!(
        send(&alice, by_phone_at(&alice, &phone, -61)).await,
        Err(ErrorKind::BadRequest)
    );
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}

fn by_phone_at(alice: &Running, phone: &AccountKey, minutes: i64) -> Signed<Message> {
    let mut signed = by_phone(alice, phone, "lead");
    let at = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(minutes);
    signed.body.at = agency_proto::clock::format(at);
    Signed::sign(Kind::Message, signed.body, signed.signer, phone).unwrap()
}

#[tokio::test]
async fn at_most_thirty_messages_an_hour_from_one_member_to_one_team() {
    let (alice, memory, phone) = ready().await;
    for _ in 0..MESSAGES_PER_HOUR {
        assert_eq!(
            send(&alice, by_phone(&alice, &phone, "lead")).await,
            Ok(Accepted::Applied)
        );
    }
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "lead")).await,
        Err(ErrorKind::Unavailable)
    );
    assert_eq!(memory.lock().unwrap().messages.len(), MESSAGES_PER_HOUR);
}

#[tokio::test]
async fn only_an_agent_the_runtime_offers_is_written_to() {
    let (alice, memory, phone) = ready().await;
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "swe-9")).await,
        Err(ErrorKind::NotFound)
    );
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "carol")).await,
        Err(ErrorKind::NotFound),
        "a human is never written to here"
    );
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn a_runtimes_refusal_is_final_and_kept_as_refused() {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().refuses_message = Some(agency_proto::runtime::RuntimeError {
        status: 404,
        message: "\u{1b}[2J gone".into(),
    });
    let signed = by_phone(&alice, &phone, "lead");
    let error = accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        signed.clone(),
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
    assert_eq!(
        error.message, "no agent of this team takes messages at that target",
        "never the runtime's words"
    );
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    assert!(matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { state: MessageState::Refused, reason: Some(reason), .. } if !reason.contains('\u{1b}'))));
    assert_eq!(
        send(&alice, signed).await,
        Ok(Accepted::Duplicate),
        "a copy of a refused message is not handed over again"
    );
}

#[tokio::test]
async fn a_record_of_taken_messages_that_cannot_be_read_takes_no_copy_and_is_not_written_over() {
    let (alice, memory, phone) = ready().await;
    let signed = by_phone(&alice, &phone, "lead");
    assert_eq!(send(&alice, signed.clone()).await, Ok(Accepted::Applied));
    let path = alice.data_dir().join("messages-taken.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a record of ids";
    std::fs::write(&path, broken).unwrap();

    assert_eq!(
        send(&alice, signed.clone()).await,
        Err(ErrorKind::Unavailable),
        "a copy"
    );
    let other = by_phone(&alice, &phone, "lead");
    assert_eq!(
        send(&alice, other.clone()).await,
        Err(ErrorKind::Unavailable),
        "a new one"
    );

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        1,
        "nothing was handed again"
    );
    std::fs::write(&path, good).unwrap();
    assert_eq!(send(&alice, signed).await, Ok(Accepted::Duplicate));
    assert_eq!(send(&alice, other).await, Ok(Accepted::Applied));
}

#[tokio::test]
async fn a_conversation_that_cannot_be_read_takes_no_message_and_is_not_written_over() {
    let (alice, memory, phone) = ready().await;
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "lead")).await,
        Ok(Accepted::Applied)
    );
    let path = alice.data_dir().join("conversations/acme/app.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a conversation";
    std::fs::write(&path, broken).unwrap();

    let next = by_phone(&alice, &phone, "lead");
    assert_eq!(
        send(&alice, next.clone()).await,
        Err(ErrorKind::Unavailable)
    );

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        1,
        "nothing was handed over"
    );
    assert!(
        !alice.node.store().is_message_taken(&next.body.id).unwrap(),
        "the id is not taken for a message that was not kept"
    );
    std::fs::write(&path, good).unwrap();
    assert_eq!(send(&alice, next).await, Ok(Accepted::Applied));
}

#[tokio::test]
async fn a_runtime_that_cannot_act_now_frees_the_slot_for_the_next_try() {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().refuses_message = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "busy".into(),
    });
    let signed = by_phone(&alice, &phone, "lead");
    assert_eq!(
        send(&alice, signed.clone()).await,
        Err(ErrorKind::Unavailable)
    );
    assert!(!alice
        .node
        .store()
        .is_message_taken(&signed.body.id)
        .unwrap());
    assert!(alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap()
        .is_empty());
    memory.lock().unwrap().refuses_message = None;
    assert_eq!(
        send(&alice, signed).await,
        Ok(Accepted::Applied),
        "the outbox's next try is taken anew"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn messages_sent_at_once_still_stop_at_the_hourly_limit() {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().message_delay = Some(std::time::Duration::from_millis(200));
    let mut tasks = vec![];
    for _ in 0..80 {
        let (signed, node) = (by_phone(&alice, &phone, "lead"), alice.node.clone());
        tasks.push(tokio::spawn(async move {
            accept_message(
                &node,
                &id("acme"),
                &id("app"),
                signed,
                agency_core::unseen::Asker::Federation,
            )
            .await
            .map_err(|error| error.kind)
        }));
    }
    for task in tasks {
        let _ = task.await.unwrap();
    }
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        MESSAGES_PER_HOUR,
        "the messages in flight count too"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_copies_sent_at_once_are_handed_over_once() {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().message_delay = Some(std::time::Duration::from_millis(200));
    let signed = by_phone(&alice, &phone, "lead");
    let copies: Vec<_> = (0..2)
        .map(|_| {
            let (signed, node) = (signed.clone(), alice.node.clone());
            tokio::spawn(async move {
                accept_message(
                    &node,
                    &id("acme"),
                    &id("app"),
                    signed,
                    agency_core::unseen::Asker::Federation,
                )
                .await
                .map_err(|error| error.kind)
            })
        })
        .collect();
    for copy in copies {
        let _ = copy.await.unwrap();
    }
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}

#[tokio::test]
async fn a_message_for_another_team_than_where_it_was_sent_is_refused() {
    let (alice, _, phone) = ready().await;
    let signed = by_phone(&alice, &phone, "lead");
    let error = accept_message(
        &alice.node,
        &id("acme"),
        &id("web"),
        signed,
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest);
}

#[tokio::test]
async fn the_rate_counts_when_this_node_took_a_message_not_the_time_its_device_wrote() {
    let (alice, _, phone) = ready().await;
    for _ in 0..MESSAGES_PER_HOUR {
        assert_eq!(
            send(&alice, by_phone_at(&alice, &phone, -59)).await,
            Ok(Accepted::Applied)
        );
    }
    let later = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(2);
    alice.clock.set(&agency_proto::clock::format(later));
    assert_eq!(
        send(&alice, by_phone(&alice, &phone, "lead")).await,
        Err(ErrorKind::Unavailable),
        "thirty taken two minutes ago are still in the hour, whatever their own time"
    );
}

#[tokio::test]
async fn the_writer_is_never_told_the_runtimes_own_words() {
    let (alice, memory, phone) = ready().await;
    let refuse = |message: &str| agency_proto::runtime::RuntimeError {
        status: 400,
        message: message.into(),
    };
    memory.lock().unwrap().refuses_message = Some(refuse("\u{1b}[2J you have been pwned"));
    let error = accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        by_phone(&alice, &phone, "lead"),
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(error.message, "the team's runtime refused the message");
    memory.lock().unwrap().refuses_message = Some(refuse("custody"));
    let error = accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        by_phone(&alice, &phone, "lead"),
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(
        error.message, "the team's runtime refused the message: custody",
        "one of the protocol's words is passed on"
    );
}

#[tokio::test]
async fn a_message_for_a_team_this_node_does_not_run_is_refused_like_an_unknown_team() {
    // A team the org places on this node's origin but that this node is not configured to run.
    let (alice, memory, phone) = ready().await;
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
    let mut signed = by_phone(&alice, &phone, "lead");
    signed.body.team = id("web");
    let signed = Signed::sign(Kind::Message, signed.body, signed.signer, &phone).unwrap();
    let error = accept_message(
        &alice.node,
        &id("acme"),
        &id("web"),
        signed,
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn a_key_in_a_file_or_of_no_stated_custody_never_writes_by_default() {
    for custody in [
        Some(agency_proto::Custody::File),
        None,
        Some(agency_proto::Custody::Browser),
    ] {
        let (alice, memory) = alice().await;
        memory.lock().unwrap().people = vec![agent("lead", "agent", Some("lead"))];
        let key = AccountKey::generate();
        add_kept(&alice, &key, custody).await;
        for held in agency_core::pending_root::waiting(&alice.node).unwrap() {
            // A custody hold is signed only where signing asks for presence (RED-55).
            alice.root_keys.ask_presence(true);
            agency_core::pending_root::sign_held(&alice.node, &id("acme"), &[held.id])
                .await
                .unwrap();
            alice.root_keys.ask_presence(false);
        }
        assert_eq!(
            send(&alice, by_phone(&alice, &key, "lead")).await,
            Err(ErrorKind::Forbidden),
            "{custody:?}"
        );
        assert!(memory.lock().unwrap().messages.is_empty());
    }
}

#[tokio::test]
async fn a_team_takes_no_browser_key_by_its_nodes_own_setting() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("lead", "agent", Some("lead"))];
    let browser = AccountKey::generate();
    add_kept(&alice, &browser, Some(agency_proto::Custody::Browser)).await;
    for held in agency_core::pending_root::waiting(&alice.node).unwrap() {
        // A custody hold is signed only where signing asks for presence (RED-55).
        alice.root_keys.ask_presence(true);
        agency_core::pending_root::sign_held(&alice.node, &id("acme"), &[held.id])
            .await
            .unwrap();
        alice.root_keys.ask_presence(false);
    }
    alice
        .node
        .update_config(|config| {
            let team = config.teams[0].clone();
            config.teams[0] = team.with_talk_custody(vec![
                agency_proto::Custody::Hardware,
                agency_proto::Custody::Browser,
            ]);
        })
        .unwrap();
    assert_eq!(
        send(&alice, by_phone(&alice, &browser, "lead")).await,
        Err(ErrorKind::Forbidden),
        "a node's own talk never widens who writes to its agents (agency#2824): only the definition's does"
    );
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn a_wrong_talk_setting_of_the_node_is_not_read_and_messages_stay_on() {
    for (custody, wanted) in [
        (
            vec![agency_proto::Custody::Hardware, agency_proto::Custody::File],
            "custody lists file",
        ),
        (vec![], "custody is empty"),
    ] {
        let (alice, memory, phone) = ready().await;
        alice
            .node
            .update_config(|config| {
                let team = config.teams[0].clone();
                config.teams[0] = team.with_talk_custody(custody.clone());
            })
            .unwrap();
        let definition = alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body;
        let hosted = alice.node.hosted(&id("acme"), &id("app")).unwrap();
        assert!(
            hosted.talk_problem(None).unwrap().contains(wanted),
            "it is wrong"
        );
        assert_eq!(
            hosted.talk_problem(Some(&definition)),
            None,
            "and it is not read"
        );
        let accepted = accept_message(
            &alice.node,
            &id("acme"),
            &id("app"),
            by_phone(&alice, &phone, "lead"),
            agency_core::unseen::Asker::Federation,
        )
        .await
        .unwrap();
        assert_eq!(
            accepted,
            Accepted::Applied,
            "the default lets the hardware write"
        );
        assert_eq!(memory.lock().unwrap().messages.len(), 1);
        let view = common::get(&alice, "/api/orgs/acme/teams/app/view")
            .send()
            .await
            .unwrap();
        assert_eq!(view.status(), 200, "the node still serves the team");
    }
}

#[test]
fn a_team_that_says_nothing_of_talk_takes_hardware_keys_only() {
    let team = agency_core::config::HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]),
    );
    assert_eq!(
        team.talk_custody(None),
        Ok(vec![agency_proto::Custody::Hardware]),
        "absent means the default, not nothing"
    );
    assert_eq!(team.talk_problem(None), None);
}

#[tokio::test]
async fn a_team_that_moved_away_takes_no_message_for_its_agents() {
    let (alice, memory, phone) = ready().await;
    alice
        .clock
        .advance(agency_proto::clock::Duration::minutes(1));
    agency_core::orgs::move_team(
        &alice.node,
        &id("acme"),
        &id("app"),
        "http://127.0.0.1:9".into(),
    )
    .unwrap();
    let signed = by_phone(&alice, &phone, "lead");
    let refused = accept_message(
        &alice.node,
        &id("acme"),
        &id("app"),
        signed,
        agency_core::unseen::Asker::Federation,
    )
    .await
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert_eq!(
        refused.code,
        Some(agency_proto::refusal::RefusalCode::TeamMovedAway)
    );
    assert!(
        refused.message.contains("http://127.0.0.1:9"),
        "{refused:?}"
    );
    assert!(
        memory.lock().unwrap().messages.is_empty(),
        "nothing reached the runtime"
    );
    assert!(alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap()
        .is_empty());
}

/// The team's node refuses a text over 4,000 characters before its id is taken or its runtime sees a word.
#[tokio::test]
async fn the_team_node_refuses_a_text_over_the_limit_before_its_id_is_taken() {
    let (alice, memory, phone) = ready().await;
    let mut body = by_phone(&alice, &phone, "lead").body;
    body.text = "a".repeat(4001);
    let signed = Signed::sign(Kind::Message, body, phone.public().device_id(), &phone).unwrap();
    assert_eq!(
        send(&alice, signed.clone()).await,
        Err(ErrorKind::BadRequest)
    );
    assert!(!alice
        .node
        .store()
        .is_message_taken(&signed.body.id)
        .unwrap());
    assert!(memory.lock().unwrap().messages.is_empty());
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
}
