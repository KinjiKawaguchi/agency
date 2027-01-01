//! What the node says of a JSON file of its data directory that cannot be read, for each read of one: the file's own
//! name and that it could not be read, and nothing of what it holds. Such an error reaches answers and log lines.
//!
//! Property: the error of a file that does not parse is the same text whatever the file holds. Assumed: the operating
//! system's words for a read that fails hold nothing of the file.
use agency_adapters::files::DataDir;
use agency_core::plugins::AttachmentOf;
use agency_core::ports::{
    AboutStore, AgentKeyStore, AppliedLog, BoundReaderStore, ClaimStore, ClientsSeenStore,
    ConfigStore, ConversationStore, DecisionLogStore, DeviceClientStore, DeviceRequestStore,
    GuestStore, InviteStore, OrgStore, OutboxStore, OutcomeStore, OwnOriginStore, PendingRootStore,
    PluginStore, PushStore, ReleaseStore, ReplicaStore, ShipLedger, TimelineStore,
};
use agency_core::{Error, Result};
use agency_proto::client::GuestRef;
use agency_proto::{EnvelopeId, Id};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::TempDir;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn acme() -> Id {
    id("acme")
}

fn web() -> Id {
    id("web")
}

fn message() -> EnvelopeId {
    EnvelopeId::from_bytes([7; 16])
}

fn guest() -> GuestRef {
    GuestRef {
        member: id("bob"),
        org: acme(),
    }
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One read of the data directory.
struct Read {
    /// The file it reads.
    file: String,
    /// What it says of that file when it does not parse.
    said: String,
    read: fn(&DataDir) -> Result<()>,
}

/// A read of one file, which the error names by its own name.
fn one(file: &str, read: fn(&DataDir) -> Result<()>) -> Read {
    named(file, file.rsplit('/').next().unwrap(), read)
}

/// A read of one file, which the error names as `name`.
fn named(file: &str, name: &str, read: fn(&DataDir) -> Result<()>) -> Read {
    Read {
        file: file.to_owned(),
        said: format!("{name} of this node could not be read: it does not parse"),
        read,
    }
}

/// A read of every file of `folder`, of which `name` is one.
fn all_of(folder: &str, name: &str, read: fn(&DataDir) -> Result<()>) -> Read {
    Read {
        file: format!("{folder}/{name}"),
        said: format!("the {folder} of this node could not be read: {name}: it does not parse"),
        read,
    }
}

/// A read of a file with a value on each line.
fn lines(name: &str, read: fn(&DataDir) -> Result<()>) -> Read {
    Read {
        file: format!("outcomes/{name}"),
        said: format!("{name} of this node could not be read: line 1 does not parse"),
        read,
    }
}

fn records_of_the_node() -> Vec<Read> {
    vec![
        one("own-origins.json", |data| data.own_origins().map(|_| ())),
        one("bound-readers.json", |data| {
            data.bound_readers().map(|_| ())
        }),
        one("clients-seen.json", |data| data.clients_seen().map(|_| ())),
        one("releases.json", |data| data.release_book().map(|_| ())),
        one("release-dates.json", |data| {
            data.release_dates().map(|_| ())
        }),
        named("about/acme.json", "about/acme.json", |data| {
            data.peer_abouts(&acme()).map(|_| ())
        }),
        one("runtime-releases.json", |data| {
            agency_adapters::runtime_releases::read(data).map(|_| ())
        }),
        one("applied.json", |data| {
            data.is_applied(&message()).map(|_| ())
        }),
        one("prioritized.json", |data| {
            data.last_prioritized(&acme(), &web(), "t-1").map(|_| ())
        }),
        one("task-changes.json", |data| {
            data.last_task_change(&acme(), &web(), "assign", "t-1")
                .map(|_| ())
        }),
        one("decisions.json", |data| {
            data.recent_decisions(1).map(|_| ())
        }),
        all_of("outbox", "a.json", |data| {
            data.pending_parcels().map(|_| ())
        }),
        all_of("refused", "a.json", |data| {
            data.refused_parcels().map(|_| ())
        }),
        one("push-tokens.json", |data| data.push_tokens().map(|_| ())),
        one("push-retries.json", |data| data.push_retries().map(|_| ())),
        one("web-push-subscriptions.json", |data| {
            data.web_subscriptions().map(|_| ())
        }),
        one("notified.json", |data| data.notified().map(|_| ())),
        one("desk-refresh.json", |data| data.desk_refresh().map(|_| ())),
    ]
}

fn records_of_who_may_do_what() -> Vec<Read> {
    vec![
        one("agent-keys.json", |data| data.agent_keys().map(|_| ())),
        one("agent-asks.json", |data| data.agent_asks().map(|_| ())),
        one("device-requests.json", |data| {
            data.device_requests().map(|_| ())
        }),
        one("device-clients.json", |data| {
            data.device_clients().map(|_| ())
        }),
        one("first-device-approvals.json", |data| {
            data.taken_approvals().map(|_| ())
        }),
        one("invites/a.json", |data| data.load_invite("a").map(|_| ())),
        all_of("invites", "a.json", |data| data.invites().map(|_| ())),
        one("claims/a.json", |data| data.load_claim("a").map(|_| ())),
        all_of("claims", "a.json", |data| data.claims().map(|_| ())),
        one(
            &format!("guests/{}.json", digest("bob@example.com")),
            |data| data.guest("bob@example.com").map(|_| ()),
        ),
        all_of("guests", "a.json", |data| data.guests().map(|_| ())),
        one(
            &format!("guests/notified/{}.json", digest("acme/bob")),
            |data| data.guest_notified(&guest()).map(|_| ()),
        ),
    ]
}

fn records_of_the_orgs() -> Vec<Read> {
    vec![
        named("orgs/acme.json", "orgs/acme.json", |data| {
            data.load_org(&acme()).map(|_| ())
        }),
        all_of("orgs", "acme.json", |data| data.read_orgs().map(|_| ())),
        one("orgs/acme.history/000001.json", |data| {
            data.load_org_version(&acme(), 1).map(|_| ())
        }),
        one("orgs/acme.history/000001.taken.json", |data| {
            data.version_taken(&acme(), 1).map(|_| ())
        }),
        one("orgs/acme.history/000001.recovery-start.json", |data| {
            data.recovery_started(&acme(), 1).map(|_| ())
        }),
        one("orgs/acme.unit-marks.json", |data| {
            data.unit_marks(&acme()).map(|_| ())
        }),
        one("suspended-unit-keys.json", |data| {
            data.suspended_unit_keys(&acme()).map(|_| ())
        }),
        all_of("pending-root", "a.json", |data| {
            data.pending_roots().map(|_| ())
        }),
        all_of("waiting-joins", "acme.json", |data| {
            data.waiting_joins().map(|_| ())
        }),
        one("replicas/acme/web.json", |data| {
            data.load_replica(&acme(), &web()).map(|_| ())
        }),
        lines("acme.jsonl", |data| data.observations(&acme()).map(|_| ())),
        lines("acme.ships.jsonl", |data| data.ships(&acme()).map(|_| ())),
    ]
}

fn records_of_the_teams() -> Vec<Read> {
    let timeline = format!("timelines/acme/web/{}.json", digest("dev"));
    let timeline_said = format!("timelines/{}.json", digest("dev"));
    vec![
        one("messages-taken.json", |data| {
            data.is_message_taken(&message()).map(|_| ())
        }),
        one("conversation-reads.json", |data| {
            data.conversation_reads().map(|_| ())
        }),
        one("conversations/acme/web.json", |data| {
            data.conversation(&acme(), &web()).map(|_| ())
        }),
        one("conversations/acme/web.marks.json", |data| {
            data.conversation_marks(&acme(), &web()).map(|_| ())
        }),
        one("agent-messages/acme/sent.json", |data| {
            data.agent_messages_sent(&acme()).map(|_| ())
        }),
        one("agent-messages/acme/web.taken.json", |data| {
            data.agent_messages_taken(&acme(), &web()).map(|_| ())
        }),
        one("agent-messages/acme/web.taken.json", |data| {
            data.agent_message_record(&acme(), &web(), &message())
                .map(|_| ())
                .map_err(Error::internal)
        }),
        one("agent-messages/acme/copies.json", |data| {
            data.agent_message_copies(&acme()).map(|_| ())
        }),
        one("agent-messages/acme/copies-dropped.json", |data| {
            data.agent_message_copies_dropped(&acme()).map(|_| ())
        }),
        one("plugins/state.json", |data| data.plugin_state().map(|_| ())),
        one("plugin-answers/acme/app/deps.json", |data| {
            let attachment = AttachmentOf {
                org: acme(),
                unit: id("app"),
                plugin: id("deps"),
            };
            data.plugin_answer(&attachment).map(|_| ())
        }),
        one("rule-breakings.json", |data| {
            data.rule_breakings().map(|_| ())
        }),
        one("kpi-sources.json", |data| data.kpi_sources().map(|_| ())),
        one("kpi-link-starts.json", |data| {
            data.kpi_link_starts().map(|_| ())
        }),
        named(&timeline, &timeline_said, |data| {
            data.timeline(&acme(), &web(), "dev").map(|_| ())
        }),
        named(&timeline, &timeline_said, |data| {
            let found = data.timeline_agents(&acme(), &web())?;
            found
                .unreadable
                .first()
                .map_or(Ok(()), |said| Err(Error::internal(said.clone())))
        }),
    ]
}

/// Every read of a JSON file of the data directory, `config.json` apart: it may name a setting (below).
fn reads() -> Vec<Read> {
    [
        records_of_the_node(),
        records_of_who_may_do_what(),
        records_of_the_orgs(),
        records_of_the_teams(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A new data directory that holds `bytes` as `file` and nothing else.
fn holding(file: &str, bytes: &[u8]) -> (TempDir, DataDir) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    let data = DataDir::new(dir.path().to_owned());
    (dir, data)
}

/// Contents with `word` where a file's type has a number, a list, a record, a member, a variant or an id: each is
/// refused by the parser in words of its own.
fn contents(word: &str) -> [String; 6] {
    [
        word.to_owned(),
        format!("\"{word}\""),
        format!("[\"{word}\"]"),
        format!("{{\"{word}\": 1}}"),
        format!("[{{\"{word}\": \"{word}\"}}]"),
        format!("\"{word} at line 7 column 1\""),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn a_file_that_does_not_parse_is_said_in_the_same_words_whatever_it_holds(
        word in "[a-z]{12,20}",
    ) {
        for Read { file, said, read } in reads() {
            for (index, content) in contents(&word).iter().enumerate() {
                let (_dir, data) = holding(&file, content.as_bytes());
                match read(&data) {
                    // The content may be what the file is for: a list of words, say.
                    Ok(()) => prop_assert!(index > 0, "{file}: read from what is no JSON"),
                    Err(error) => prop_assert_eq!(&error.message, &said, "{}", file),
                }
            }
        }
    }

    #[test]
    fn a_file_that_is_no_text_is_named_and_nothing_of_it_is_said(word in "[a-z]{12,20}") {
        for Read { file, read, .. } in reads() {
            let (_dir, data) = holding(&file, &[word.as_bytes(), &[0xff]].concat());
            let error = read(&data).unwrap_err().message;
            let name = file.rsplit('/').next().unwrap();
            prop_assert!(error.contains(name), "{file}: {error}");
            prop_assert!(error.contains("could not be read"), "{file}: {error}");
            prop_assert!(!error.contains(&word), "{file}: {error}");
        }
    }

    /// `config.json`: the setting this release does not know is named, so that the owner can mend it, and neither its
    /// value nor one of the wrong kind is. (The word given for one of a closed list of words is named too.)
    #[test]
    fn of_the_settings_only_the_name_of_an_unknown_one_is_said(
        setting in "[a-z]{12,20}",
        value in "[A-Z]{12,20}",
    ) {
        let said_of = |content: &str| {
            let (_dir, data) = holding("config.json", content.as_bytes());
            data.load_config().unwrap_err().message
        };
        let unknown = said_of(&format!("{{\"{setting}\": \"{value}\"}}"));
        prop_assert!(unknown.contains("config.json"), "{unknown}");
        prop_assert!(unknown.contains(&setting), "{unknown}");
        prop_assert!(!unknown.contains(&value), "{unknown}");
        for content in [
            value.clone(),
            format!("\"{value}\""),
            format!("[\"{value}\"]"),
            format!("{{\"url\": [\"{value}\"]}}"),
            format!("{{\"account\": \"{value}\"}}"),
        ] {
            let said = said_of(&content);
            prop_assert!(said.contains("config.json"), "{said}");
            prop_assert!(!said.contains(&value), "{said}");
        }
    }
}

/// What is there and cannot be read is never taken for what is not there. A folder in the file's place cannot be read
/// as a file, whoever runs the test.
#[test]
fn a_file_that_is_not_there_is_no_error_and_one_that_cannot_be_read_is() {
    for Read { file, read, .. } in reads() {
        let dir = TempDir::new().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        read(&data).unwrap_or_else(|error| panic!("{file} is not there: {error}"));
        std::fs::create_dir_all(dir.path().join(&file)).unwrap();
        let error = read(&data).unwrap_err().message;
        let name = Path::new(&file).file_name().unwrap().to_str().unwrap();
        assert!(error.contains(name), "{file}: {error}");
        assert!(error.contains("could not be read"), "{file}: {error}");
    }
}
