//! `agency sequencer-key-set`, `unit-key-set`, `unit-key-remove`, `unit-key-suspend` and `unit-key-resume`, on the root
//! key's node (agency#684): the key this node marks a unit-signed version with, the units a member signs the changes
//! below with a key of their own, and this node's own pause of one of those keys.
use crate::dept_cli::{id, report};
use crate::unit_agent_key_cli::{unit_key_set_agent, AgentDelegationArgs};
use crate::unit_cli::confirm;
use agency_core::{unit_delegations, unit_take_back, Node};
use agency_proto::unit_keys::Delegation;
use agency_proto::{Id, PublicKey};
use anyhow::Result;
use clap::Args;

/// Makes a new sequencer key on this node, which marks each version a unit's key signs (on the root key's node)
#[derive(Args)]
pub struct SequencerKeySet {
    #[arg(long)]
    org: String,
}

/// Lets a member, or with `--agent` an agent of the unit, sign the changes below a unit with a key of their own (on the
/// root key's node)
///
/// With `--agent` and no reach named, the delegation is the whole subtree. Its key may then move any team under the
/// unit, the teams the root adds there later and the teams in a unit another person heads among them, but only to a
/// node the org already uses (one that runs a team of the org; a move to any other node waits for your signature).
/// There the team starts at once, with the command that node runs its teams with (`runtime` in its config.json, or the
/// team's own entry there), and receives its messages and decisions. You are told of each move, and `agency unit-take-back` can move the team back.
/// Name `--reach-units` and `--reach-agents` to hand over less.
#[derive(Args)]
pub struct UnitKeySet {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    /// The agent that holds the key, instead of a member (an agent id in the unit); its reach and limits are the options below
    /// (--units and --agents are a member's only: an agent's key is limited by --per-hour, --per-day and the removals)
    #[arg(long, conflicts_with_all = ["account", "units", "agents"])]
    agent: Option<String>,
    /// The member who holds the key (a member id; never an agent or a node account)
    #[arg(long, required_unless_present = "agent")]
    account: Option<String>,
    /// The key's public key (Ed25519, base64)
    #[arg(long)]
    public_key: String,
    /// The most units below the unit that a version this key signs may have
    #[arg(long, required_unless_present = "agent")]
    units: Option<u32>,
    /// The most agents in the unit and below that a version this key signs may have
    #[arg(long, required_unless_present = "agent")]
    agents: Option<u32>,
    #[command(flatten)]
    pub(crate) agent_options: AgentDelegationArgs,
}

/// Takes a unit's key away: it signs nothing from the next version on (on the root key's node)
#[derive(Args)]
pub struct UnitKeyRemove {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
}

/// Pauses (or with `unit-key-resume`, lets go on) marking what a unit's key signs, on this node only and with no new
/// version: for a key that may be lost. It stops the keys handed on from it too, and stays with the key, not the unit: a
/// new key set for the unit is marked
#[derive(Args)]
pub struct UnitKeySuspend {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
}

/// Returns what an agent's delegation may change to an earlier version, and suspends its key and the keys below it, in
/// one step (on the root key's node): shows the difference first and asks, as every version the root key signs
#[derive(Args)]
pub struct UnitTakeBack {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    /// The version to return to (default: the version before the newest one the unit's key signed)
    #[arg(long)]
    version: Option<u64>,
    /// Signs without asking
    #[arg(long)]
    yes: bool,
}

pub fn sequencer_key_set(node: &Node, args: SequencerKeySet) -> Result<()> {
    let doc = unit_delegations::set_sequencer_key(node, &id(&args.org)?)?;
    report(
        format!(
            "Made a sequencer key for org {} on this node; it marks the versions a unit's key signs, without asking anyone",
            args.org
        ),
        &doc,
    );
    Ok(())
}

pub fn unit_key_set(node: &Node, args: UnitKeySet) -> Result<()> {
    let public_key = PublicKey::try_from(args.public_key).map_err(anyhow::Error::msg)?;
    if let Some(agent) = &args.agent {
        let (org, unit) = (id(&args.org)?, id(&args.unit)?);
        return unit_key_set_agent(
            node,
            &org,
            &unit,
            &id(agent)?,
            public_key,
            &args.agent_options,
        );
    }
    let (org, unit) = (id(&args.org)?, id(&args.unit)?);
    anyhow::ensure!(
        !args.agent_options.is_given(),
        "the reach, end, budget and limits are those of a delegation to an agent: name it with --agent"
    );
    // Clap asks for these when no agent is named.
    let (account, units, agents) = (
        args.account.unwrap_or_default(),
        args.units.unwrap_or_default(),
        args.agents.unwrap_or_default(),
    );
    let delegation = Delegation {
        unit: unit.clone(),
        account: id(&account)?,
        public_key,
        units,
        agents,
    };
    let doc = unit_delegations::set_delegation(node, &org, delegation)?;
    report(
        format!(
            "{account} now signs the changes below unit {unit} of org {org} with key {}",
            doc.body
                .root
                .delegations
                .iter()
                .find(|one| one.unit.as_str() == args.unit)
                .map_or_else(String::new, |one| one.public_key.fingerprint())
        ),
        &doc,
    );
    say_if_suspended(node, &org, &unit)?;
    Ok(())
}

pub fn unit_key_remove(node: &Node, args: UnitKeyRemove) -> Result<()> {
    let doc = unit_delegations::remove_delegation(node, &id(&args.org)?, &id(&args.unit)?)?;
    report(
        format!(
            "Unit {} of org {} has no key of its own any more",
            args.unit, args.org
        ),
        &doc,
    );
    Ok(())
}

/// Says that this node marks nothing the key of `unit` signs, if a suspension kept from before stops it: the owner who
/// names a key or resumes one is not left to learn it from the holder.
pub(crate) fn say_if_suspended(node: &Node, org: &Id, unit: &Id) -> Result<bool> {
    let Some(doc) = node.store().load_org(org)? else {
        return Ok(false);
    };
    let Some(by) = unit_delegations::suspended_by(node, &doc.body, unit)? else {
        return Ok(false);
    };
    println!(
        "This node still marks nothing the key of unit {unit} of org {org} signs: the key of unit {by} is suspended (`agency unit-key-resume --org {org} --unit {by}` lets it again)"
    );
    Ok(true)
}

pub fn unit_key_suspend(node: &Node, args: UnitKeySuspend, is_suspended: bool) -> Result<()> {
    let (org, unit) = (id(&args.org)?, id(&args.unit)?);
    unit_delegations::suspend(node, &org, &unit, is_suspended)?;
    if is_suspended {
        println!(
            "This node marks nothing the key of unit {} of org {} signs, nor a key handed on from it, until `agency unit-key-resume`",
            args.unit, args.org
        );
    } else if !say_if_suspended(node, &org, &unit)? {
        println!(
            "This node marks what the key of unit {} of org {} signs again",
            args.unit, args.org
        );
    }
    Ok(())
}

pub fn unit_take_back(node: &Node, args: UnitTakeBack) -> Result<()> {
    let (org, unit) = (id(&args.org)?, id(&args.unit)?);
    let plan = unit_take_back::plan(node, &org, &unit, args.version)?;
    println!(
        "Taking back unit {unit} of org {org} to version {}:",
        plan.target
    );
    for line in &plan.lines {
        println!("  {line}");
    }
    if plan.lines.is_empty() {
        println!("  nothing to return: what the key may change is as it was in that version");
    }
    let keys: Vec<String> = plan.suspends.iter().map(ToString::to_string).collect();
    println!(
        "The keys of {} are suspended with it (`agency unit-key-resume` lets one again).",
        keys.join(", ")
    );
    if !plan.lines.is_empty() {
        confirm(args.yes)?;
    }
    let taken = unit_take_back::take_back(node, &org, &unit, plan)?;
    match &taken.doc {
        Some(doc) => report(
            format!(
                "Took unit {unit} of org {org} back to version {}",
                taken.plan.target
            ),
            doc,
        ),
        None => println!("No version was signed; the keys are suspended."),
    }
    Ok(())
}
