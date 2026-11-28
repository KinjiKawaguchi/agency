//! A team on this node's conversation is written under the node's write lock, from the read before it to the write
//! (`conversations::store`). `refused_here` writes a refusal or an expiry from the background outbox, beside
//! `accept_message` and the runtime's reads: without the lock it could lose their update or give a number twice, which
//! no test reaches reliably. So its source is read here: it takes the lock before it reads the conversation, and
//! before it stores it.

/// The text of `refused_here`, from its `fn` line to the next function's.
fn refused_here() -> String {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/conversations/keep.rs"
    ))
    .unwrap();
    let start = source
        .find("pub(crate) async fn refused_here(")
        .expect("refused_here is in conversations/keep.rs");
    let rest = &source[start..];
    let end = rest[1..].find("\nfn ").map_or(rest.len(), |at| at + 1);
    let end = rest[1..].find("\npub").map_or(end, |at| end.min(at + 1));
    rest[..end].to_owned()
}

#[test]
fn refused_here_takes_the_write_lock_before_it_reads_and_stores() {
    let body = refused_here();
    let lock = body
        .find("node.write_lock().lock().await")
        .expect("refused_here takes the node's write lock");
    let read = body
        .find(".conversation(")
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
