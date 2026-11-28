//! `agency unit-key-create` and `unit-apply`, on the node of the member a unit is delegated to (agency#684): the key the
//! root delegates the unit to, and the changes below the unit, signed with it and marked by the root's node.
use crate::dept_cli::{id, report};
use crate::unit_cli::{confirm, read_changes};
use agency_core::{unit_changes, Node};
use anyhow::Result;
use clap::Args;

/// Makes a key for a unit on this node and prints its public key, for the root to delegate the unit to
#[derive(Args)]
pub struct UnitKeyCreate {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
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
}

pub fn unit_key_create(node: &Node, args: UnitKeyCreate) -> Result<()> {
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

pub async fn unit_apply(node: &Node, args: UnitApply) -> Result<()> {
    let change = read_changes(&args.file)?;
    let org = id(&args.org)?;
    let current = node.store().load_org(&org);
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
