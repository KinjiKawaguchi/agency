//! `agency unit-key-create` and `unit-apply`, on the node of the member a unit is delegated to (agency#684): the key the
//! root delegates the unit to, and the changes below the unit, signed with it and marked by the root's node.
use crate::agent_key_cli::{read_key_file, write_key_file};
use crate::dept_cli::{id, report};
use crate::unit_cli::{confirm, read_changes};
use agency_core::unit_changes::Sent;
use agency_core::{agent_unit_changes, unit_changes, Node};
use agency_proto::org::OrgDefinition;
use agency_proto::Id;
use anyhow::{anyhow, Result};
use clap::Args;
use std::path::PathBuf;

/// Makes a key for a unit on this node and prints its public key, for the root to delegate the unit to
#[derive(Args)]
pub struct UnitKeyCreate {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    /// Makes the key for this agent of the unit instead of for you: written to a file only you can read (by default
    /// under $XDG_CONFIG_HOME/agency/agent-keys, never inside a git work tree), where the agent runs
    #[arg(long)]
    agent: Option<String>,
    /// Where to write the agent's private key, instead of the default; refused inside a git work tree, and if it exists
    #[arg(long, value_name = "FILE", requires = "agent")]
    out: Option<PathBuf>,
}

/// Applies a list of changes below a unit delegated to you, signed with the unit's key and marked by the root's node
#[derive(Args)]
pub struct UnitApply {
    #[arg(long)]
    org: String,
    /// The unit whose key signs
    #[arg(long)]
    unit: String,
    /// The file, as for `org-apply`: {"units": [...], "agents": [...], "remove": {"units": [], "agents": []}}
    #[arg(long)]
    file: std::path::PathBuf,
    /// Signs without asking
    #[arg(long)]
    yes: bool,
    /// Signs as this agent of the unit, with the key it holds (`--key-file`), instead of as the member the unit is
    /// delegated to; the root's node marks the change, or holds it for its owner
    #[arg(long, requires = "key_file")]
    agent: Option<String>,
    /// The file `unit-key-create --agent` wrote
    #[arg(long, value_name = "FILE", requires = "agent")]
    key_file: Option<PathBuf>,
    /// The words of whoever asked for the change, which the owner reads in the notice, quoted, and which decide nothing
    #[arg(long, requires = "agent")]
    note: Option<String>,
}

/// The setting that lets a unit's key be kept where signing asks for no presence, on a system other than Linux.
const IN_FILES_SETTING: &str = "AGENCY_UNIT_KEYS_IN_FILES";

pub fn unit_key_create(node: &Node, args: UnitKeyCreate) -> Result<()> {
    if let Some(agent) = &args.agent {
        return agent_key_create(node, &args, agent);
    }
    if !unit_changes::keys_need_presence(node) {
        let is_allowed = cfg!(target_os = "linux")
            || std::env::var_os(IN_FILES_SETTING).is_some_and(|value| value == "1");
        anyhow::ensure!(
            is_allowed,
            "this node keeps keys in files, where a unit's key signs without asking you, whenever any program of your OS user asks; keep root keys in the keychain (`rootKeys: keychain`), or set {IN_FILES_SETTING}=1 to keep the unit's key in a file all the same"
        );
        println!(
            "This node keeps keys in files: the unit's key will sign without asking you, whenever a program of your OS user asks."
        );
    }
    let key = unit_changes::create_key(node, &id(&args.org)?, &id(&args.unit)?)?;
    println!(
        "Made a key for unit {} of org {}. Give the root this public key, for `agency unit-key-set --org {} --unit {} --account {} --public-key <key> --units <n> --agents <n>`:",
        args.unit,
        args.org,
        args.org,
        args.unit,
        node.account()
    );
    println!("{}", key.encoded());
    Ok(())
}

/// `unit-key-create --agent`: the key goes to a file of its own, where the agent runs; nothing is signed.
fn agent_key_create(node: &Node, args: &UnitKeyCreate, agent: &str) -> Result<()> {
    let (org, unit, agent) = (id(&args.org)?, id(&args.unit)?, id(agent)?);
    let current = node
        .store()
        .load_org(&org)?
        .ok_or_else(|| anyhow!("this node does not hold org {org}"))?;
    ensure_has_unit(&current.body, &org, &unit)?;
    let stem = format!("{org}-unit-{unit}-{agent}");
    let (key, path) = write_key_file("agent-keys", &stem, agent.as_str(), args.out.as_deref())?;
    println!(
        "Wrote the key of {agent} for unit {unit} of org {org} to {} (only you can read it). Every process of your OS user can use it: run each agent that holds one under an account of its own.",
        path.display()
    );
    println!(
        "Give the root this public key, for `agency unit-key-set --org {org} --unit {unit} --agent {agent} --public-key <key>` (the whole unit is the reach unless it names less):"
    );
    println!("{}", key.public().encoded());
    Ok(())
}

/// Refuses a unit `definition` does not have: a key made for it would be delegated to nothing.
fn ensure_has_unit(definition: &OrgDefinition, org: &Id, unit: &Id) -> Result<()> {
    anyhow::ensure!(
        definition.units().any(|one| &one.id == unit),
        "org {org} has no unit {unit}"
    );
    Ok(())
}

pub async fn unit_apply(node: &Node, args: UnitApply) -> Result<()> {
    let change = read_changes(&args.file)?;
    let org = id(&args.org)?;
    if let Some(agent) = &args.agent {
        return agent_apply(node, &args, &org, agent, &change).await;
    }
    let current = node.store().load_org(&org)?;
    for line in agency_core::change_plan::describe(&change, current.as_ref().map(|doc| &doc.body)) {
        println!("{line}");
    }
    confirm(args.yes)?;
    let doc = unit_changes::apply(node, &org, &id(&args.unit)?, &change).await?;
    report(
        format!(
            "Changed what is below unit {} of org {}, marked by the root's node",
            args.unit, args.org
        ),
        &doc,
    );
    Ok(())
}

/// `unit-apply --agent`: the change signed with the agent's key, sent to the root's node.
async fn agent_apply(
    node: &Node,
    args: &UnitApply,
    org: &agency_proto::Id,
    agent: &str,
    change: &agency_core::reorganize::Reorganization,
) -> Result<()> {
    let key_file = args
        .key_file
        .as_deref()
        .expect("clap asks for it with --agent");
    let key = read_key_file(key_file)?;
    let current = node.store().load_org(org)?;
    for line in agency_core::change_plan::describe(change, current.as_ref().map(|doc| &doc.body)) {
        println!("{line}");
    }
    confirm(args.yes)?;
    let sent = agent_unit_changes::apply_as_agent(
        node,
        org,
        &id(&args.unit)?,
        &id(agent)?,
        &key,
        args.note.clone(),
        change,
    )
    .await?;
    match sent {
        Sent::Marked(doc) => report(
            format!(
                "Changed what is below unit {} of org {}, marked by the root's node",
                args.unit, args.org
            ),
            &doc,
        ),
        Sent::Held(held) => println!(
            "The root's node holds this change for its owner to sign ({}): {}",
            held.pending, held.message
        ),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::Root;
    use agency_proto::org_units::OrgUnit;
    use agency_proto::AccountKey;

    #[test]
    fn a_key_is_made_only_for_a_unit_the_org_has() {
        let root = Root::new(
            id("alice").unwrap(),
            AccountKey::from_seed([1; 32]).public(),
        );
        let unit = OrgUnit::new(id("dev").unwrap(), "Dev");
        let definition = OrgDefinition::new(
            id("acme").unwrap(),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        )
        .with_units(vec![unit]);
        let (org, dev, ops) = (id("acme").unwrap(), id("dev").unwrap(), id("ops").unwrap());
        assert!(ensure_has_unit(&definition, &org, &dev).is_ok());
        let refused = ensure_has_unit(&definition, &org, &ops)
            .unwrap_err()
            .to_string();
        assert_eq!(refused, "org acme has no unit ops");
    }
}
