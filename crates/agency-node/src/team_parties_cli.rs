//! `agency team-parties`: a team's owner and its participants, named in the org's definition on the root key's node
//! (docs/protocol.md, "A team's owner and participants").
use agency_core::team_parties;
use agency_core::Node;
use agency_proto::Id;
use anyhow::{anyhow, Result};
use clap::Args;
use std::collections::BTreeMap;

fn id(raw: &str) -> Result<Id> {
    Id::parse(raw).map_err(anyhow::Error::msg)
}

/// Names a team's owner and its participants in the org's definition, which the team's node then reads in place of its
/// own `owner` and `people` (on the root key's node)
#[derive(Args)]
pub struct TeamParties {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The member a request with no addressee goes to
    #[arg(long, required_unless_present = "clear", conflicts_with = "clear")]
    owner: Option<String>,
    /// A participant, as `<name>=<id>`: the name the team's harness knows it by, and the id of the agent or the party
    /// of the org it is. Repeat for each; the list replaces the one the definition has
    #[arg(long = "participant", value_name = "NAME=ID", conflicts_with = "clear")]
    participants: Vec<String>,
    /// Takes the team's owner and participants out of the definition, after which its node reads its own again
    #[arg(long)]
    clear: bool,
}

/// `name=id` as the two ids, or why not.
fn participant(raw: &str) -> Result<(Id, Id)> {
    let (name, one) = raw
        .split_once('=')
        .ok_or_else(|| anyhow!("--participant {raw}: write it as <name>=<id>"))?;
    Ok((id(name)?, id(one)?))
}

fn parties(args: &TeamParties) -> Result<team_parties::Parties> {
    let Some(owner) = &args.owner else {
        return Ok(None);
    };
    let mut named = BTreeMap::new();
    for raw in &args.participants {
        let (name, one) = participant(raw)?;
        if named.insert(name.clone(), one).is_some() {
            return Err(anyhow!("--participant {name} is given twice"));
        }
    }
    Ok(Some((id(owner)?, named)))
}

pub fn team_parties(node: &Node, args: TeamParties) -> Result<()> {
    let parties = parties(&args)?;
    let doc = team_parties::set(node, &id(&args.org)?, &id(&args.team)?, parties.clone())?;
    match parties {
        Some((owner, named)) => println!(
            "Team {} of org {} is owned by {owner} and names {} participant(s) (version {})",
            args.team,
            args.org,
            named.len(),
            doc.body.version
        ),
        None => println!(
            "Team {} of org {} names no owner or participants; its node reads its own again (version {})",
            args.team, args.org, doc.body.version
        ),
    }
    Ok(())
}
