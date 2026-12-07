//! What a node keeps of its teams' conversations and of the agent messages is read whole: a file that is not there is
//! empty, and a file that is there and cannot be read or parsed is an error that names it, never an empty list that
//! the next write would put over what it held.
use agency_adapters::files::DataDir;
use agency_core::ports::ConversationStore;
use agency_proto::Id;
use std::path::Path;
use tempfile::TempDir;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// A read of the store that answers how many records it found.
type Read = Box<dyn Fn(&DataDir) -> Result<usize, agency_core::Error>>;

fn spoil(dir: &Path, relative: &str) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "{ not json").unwrap();
}

/// Each read of the store, by the file it reads, answers empty for none and the error of the file for a spoiled one.
#[test]
fn each_read_is_empty_without_its_file_and_an_error_naming_it_with_a_spoiled_one() {
    let cases: Vec<(&str, Read)> = vec![
        (
            "conversations/acme/web.json",
            Box::new(|data| {
                data.conversation(&id("acme"), &id("web"))
                    .map(|all| all.len())
            }),
        ),
        (
            "conversations/acme/web.marks.json",
            Box::new(|data| {
                data.conversation_marks(&id("acme"), &id("web"))
                    .map(|marks| usize::from(marks.next_seq != 0))
            }),
        ),
        (
            "agent-messages/acme/sent.json",
            Box::new(|data| data.agent_messages_sent(&id("acme")).map(|all| all.len())),
        ),
        (
            "agent-messages/acme/web.taken.json",
            Box::new(|data| {
                data.agent_messages_taken(&id("acme"), &id("web"))
                    .map(|all| all.len())
            }),
        ),
        (
            "agent-messages/acme/copies.json",
            Box::new(|data| data.agent_message_copies(&id("acme")).map(|all| all.len())),
        ),
        (
            "agent-messages/acme/copies-dropped.json",
            Box::new(|data| {
                data.agent_message_copies_dropped(&id("acme"))
                    .map(|all| all.len())
            }),
        ),
    ];
    for (file, read) in cases {
        let dir = TempDir::new().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        assert_eq!(read(&data).unwrap(), 0, "{file}: none kept");
        spoil(dir.path(), file);
        let error = read(&data).unwrap_err();
        let name = file.rsplit('/').next().unwrap();
        assert!(error.message.contains(name), "{file}: {error:?}");
        assert!(
            error.message.contains("could not be read"),
            "{file}: {error:?}"
        );
        assert!(
            !error.message.contains(dir.path().to_str().unwrap()),
            "no path: {error:?}"
        );
    }
}
