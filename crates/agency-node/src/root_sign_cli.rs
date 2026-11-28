//! `agency root-sign`: the changes others asked the root to sign (joins, device changes), held because the
//! root key asks for the owner's presence. Every one is listed before the one prompt, and only those are
//! signed.
use agency_core::pending_root::{self, purpose_of, sign_held, PendingRootChange, MOST_PER_PROMPT};
use agency_core::Node;
use agency_proto::Id;
use anyhow::Result;
use clap::Args;
use std::io::{BufRead, IsTerminal, Write};

/// Lists the changes held for the root key's owner and signs them, at most three per presence prompt and
/// each named in it; with `--refuse`, drops one unsigned
#[derive(Args)]
pub struct RootSign {
    /// Only this org's changes
    #[arg(long)]
    org: Option<String>,
    /// Drops this held change instead (its id as listed)
    #[arg(long)]
    refuse: Option<String>,
}

fn by_org(held: Vec<PendingRootChange>) -> Vec<(Id, Vec<PendingRootChange>)> {
    let mut groups: Vec<(Id, Vec<PendingRootChange>)> = vec![];
    for one in held {
        match groups.iter_mut().find(|(org, _)| org == &one.org) {
            Some((_, list)) => list.push(one),
            None => groups.push((one.org.clone(), vec![one])),
        }
    }
    groups
}

/// Asks at the terminal. An answer is taken only when it is typed there: from a pipe or a file, any process of
/// this OS user could answer for the owner (`echo y | agency root-sign`), so nothing is signed and the command says
/// why.
fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let is_terminal = std::io::stdin().is_terminal();
    let mut answer = String::new();
    let is_read = is_terminal && std::io::stdin().lock().read_line(&mut answer).is_ok();
    if !is_terminal {
        println!();
        println!(
            "  Not signed: agency root-sign takes its answer only when it is typed at a terminal."
        );
    }
    is_yes(is_terminal, is_read.then_some(answer.as_str()))
}

/// Whether the answer approves: typed at a terminal, and `y`.
fn is_yes(is_terminal: bool, answer: Option<&str>) -> bool {
    is_terminal && answer.is_some_and(|line| line.trim().eq_ignore_ascii_case("y"))
}

pub async fn root_sign(node: &Node, args: RootSign) -> Result<()> {
    if let Some(id) = &args.refuse {
        pending_root::refuse(node, id)?;
        println!("Dropped {id}; it will not be signed.");
        return Ok(());
    }
    let only = args
        .org
        .as_deref()
        .map(Id::parse)
        .transpose()
        .map_err(anyhow::Error::msg)?;
    let held: Vec<PendingRootChange> = pending_root::waiting(node)?
        .into_iter()
        .filter(|one| only.as_ref().is_none_or(|org| &one.org == org))
        .collect();
    if held.is_empty() {
        println!("Nothing waits for the root key.");
        return Ok(());
    }
    for (org, list) in by_org(held) {
        println!("Org {org}:");
        for one in &list {
            println!("  {}  {}  (asked {})", one.id, one.named(), one.received_at);
        }
        for group in list.chunks(MOST_PER_PROMPT) {
            if !confirm(&format!("{}?", purpose_of(&org, group))) {
                println!("  Not signed.");
                continue;
            }
            let ids: Vec<String> = group.iter().map(|one| one.id.clone()).collect();
            let run = sign_held(node, &org, &ids).await?;
            for (one, doc) in &run.signed {
                println!("  Signed: {} (version {})", one.what(), doc.body.version);
            }
            for (one, why) in &run.dropped {
                println!("  Dropped: {} ({why})", one.what());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_yes;

    #[test]
    fn only_a_y_typed_at_a_terminal_approves() {
        assert!(is_yes(true, Some("y\n")));
        assert!(is_yes(true, Some(" Y ")));
        assert!(!is_yes(true, Some("n\n")));
        assert!(!is_yes(true, Some("")));
        assert!(!is_yes(true, None));
    }

    #[test]
    fn a_y_from_a_pipe_approves_nothing() {
        assert!(!is_yes(false, Some("y\n")));
        assert!(!is_yes(false, None));
    }
}
