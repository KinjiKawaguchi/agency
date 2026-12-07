//! `agency root-sign`: the changes others asked the root to sign (joins, device changes), held because the
//! root key asks for the owner's presence. Every one is listed before the one prompt, and only those are
//! signed.
use agency_core::pending_root::{
    self, cannot_sign_here, purpose_of, sign_held, PendingRootChange, MOST_PER_PROMPT,
};
use agency_core::Node;
use agency_proto::Id;
use anyhow::Result;
use clap::Args;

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
        let Some(current) = node.store().load_org(&org)? else {
            println!("  This node does not hold the org any more; nothing of it is signed.");
            continue;
        };
        for one in &list {
            println!(
                "  {}  {}  (asked {})",
                one.id,
                one.named(&current.body),
                one.received_at
            );
        }
        // A change this node may not sign is named with why, and left out of every prompt: it stays held.
        let (signable, waiting): (Vec<PendingRootChange>, Vec<PendingRootChange>) = list
            .into_iter()
            .partition(|one| cannot_sign_here(node, &current, one).is_none());
        for one in &waiting {
            let why = cannot_sign_here(node, &current, one).unwrap_or_default();
            println!("  Waits, not signed here: {} ({why})", one.id);
        }
        for group in signable.chunks(MOST_PER_PROMPT) {
            if !crate::prompt::confirm(&format!("{}?", purpose_of(&current.body, group))) {
                println!("  Not signed.");
                continue;
            }
            let ids: Vec<String> = group.iter().map(|one| one.id.clone()).collect();
            // A run that fails is told, and the next group and org are still offered.
            let run = match sign_held(node, &org, &ids).await {
                Ok(run) => run,
                Err(error) => {
                    println!(
                        "  Not signed: {}",
                        agency_proto::org::printable(&error.to_string())
                    );
                    continue;
                }
            };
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
