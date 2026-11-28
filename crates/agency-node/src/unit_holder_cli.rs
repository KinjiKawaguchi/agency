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

/// The setting that lets a unit's key be kept where signing asks for no presence, on a system other than Linux.
const IN_FILES_SETTING: &str = "AGENCY_UNIT_KEYS_IN_FILES";

pub fn unit_key_create(node: &Node, args: UnitKeyCreate) -> Result<()> {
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
