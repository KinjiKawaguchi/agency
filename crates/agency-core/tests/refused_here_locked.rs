//! A team on this node's conversation is written under the node's write lock, from the read before it to the write
//! (`conversations::store`). `refused_here` writes a refusal or an expiry from the background outbox, beside
//! `accept_message` and the runtime's reads: without the lock it could lose their update or give a number twice, which
//! no test reaches reliably. So its source is read here: it takes the lock before it reads the conversation, and
//! before it stores it. And `settled`, which writes under the intake, leaves a team on this node to it.

/// The text of the function that starts with `signature` in conversations/keep.rs, to the next function's.
fn function(signature: &str) -> String {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/conversations/keep.rs"
    ))
    .unwrap();
    let start = source
        .find(signature)
        .expect("the function is in conversations/keep.rs");
    let rest = &source[start..];
    let end = rest[1..].find("\nfn ").map_or(rest.len(), |at| at + 1);
    let end = rest[1..].find("\npub").map_or(end, |at| end.min(at + 1));
    rest[..end].to_owned()
}

#[test]
fn refused_here_takes_the_write_lock_before_it_reads_and_stores() {
    let body = function("pub(crate) async fn refused_here(");
    let lock = body
        .find("node.write_lock().lock().await")
        .expect("refused_here takes the node's write lock");
    let read = body
        .find("conversation_to_keep(")
        .expect("refused_here reads the conversation");
    let stored = body
        .find("\n    store(")
        .expect("refused_here writes through conversations::store");
    assert!(
        lock < read && lock < stored,
        "the lock comes first:\n{body}"
    );
    assert!(
        !body.contains("save_conversation"),
        "a write goes through `store`, which numbers and prunes"
    );
}

#[test]
fn settled_leaves_a_team_on_this_node_to_refused_here() {
    let body = function("pub(crate) fn settled(");
    let local = body
        .find("if node.runs_here(&message.org, &message.team) {\n        return Ok(());")
        .expect("settled returns for a team on this node");
    let stored = body
        .find("\n    store(")
        .expect("settled writes through store");
    assert!(local < stored, "before it writes:\n{body}");
}
