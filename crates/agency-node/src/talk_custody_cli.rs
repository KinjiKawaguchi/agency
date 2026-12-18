//! `agency talk-custody`: says, on the root key's node, which devices may write to a team's agents. The setting is
//! the team's `talk` in the org's definition (docs/protocol.md, "Messages to agents"), the one the node and the
//! harness read; the node never reads one of its own. It is the use case the owner's app calls
//! (`agency_core::talk_custody_changes`), so a change that lets browsers write is held for `agency root-sign` here too.
use agency_core::talk_custody_changes::{self, TalkCustodyChange};
use agency_core::Node;
use agency_proto::org::Custody;
use agency_proto::root_change::RootAnswer;
use anyhow::{Context, Result};
use clap::Args;

/// Says which devices may write to a team's agents, in an org written in units (on the root key's node): `hardware`
/// alone, or `hardware,browser`. Letting browsers write waits for `agency root-sign`
#[derive(Args)]
pub struct TalkCustody {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The custodies of the keys the team takes messages from, separated by commas: hardware, browser
    #[arg(long, value_delimiter = ',', required = true)]
    custody: Vec<String>,
}

/// A custody as the definition writes it.
fn custody_of(raw: &str) -> Result<Custody> {
    serde_json::from_value(serde_json::Value::String(raw.trim().to_owned()))
        .with_context(|| format!("{raw:?} is no custody: say hardware or browser"))
}

pub fn talk_custody(node: &Node, args: TalkCustody) -> Result<()> {
    let org = crate::id(&args.org)?;
    let team = crate::id(&args.team)?;
    let custody = args
        .custody
        .iter()
        .map(|raw| custody_of(raw))
        .collect::<Result<Vec<_>>>()?;
    let change = TalkCustodyChange {
        team: team.clone(),
        custody,
    };
    match talk_custody_changes::request(node, &org, change)? {
        RootAnswer::Signed(doc) => println!(
            "Team {team} of org {org} takes messages from the devices it names now (version {})",
            doc.body.version
        ),
        RootAnswer::Pending(held) => println!(
            "{}\nIt waits for the root key: run `agency root-sign --org {org}`.",
            held.message
        ),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custody_is_read_as_the_definition_writes_it_and_any_other_word_is_named() {
        assert_eq!(custody_of("hardware").unwrap(), Custody::Hardware);
        assert_eq!(custody_of(" browser").unwrap(), Custody::Browser);
        for wrong in ["Hardware", "phone", ""] {
            let error = custody_of(wrong).unwrap_err().to_string();
            assert!(error.contains("no custody"), "{wrong:?}: {error}");
        }
    }
}
