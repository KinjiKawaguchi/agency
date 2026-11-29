//! `agency sequencer-key-set`, `unit-key-set`, `unit-key-remove`, `unit-key-suspend` and `unit-key-resume`, on the root
//! key's node (agency#684): the key this node marks a unit-signed version with, the units a member signs the changes
//! below with a key of their own, and this node's own pause of one of those keys.
use crate::dept_cli::{id, report};
use agency_core::{unit_delegations, Node};
use agency_proto::unit_keys::Delegation;
use agency_proto::PublicKey;
use anyhow::Result;
use clap::Args;

/// Makes a new sequencer key on this node, which marks each version a unit's key signs (on the root key's node)
#[derive(Args)]
pub struct SequencerKeySet {
    #[arg(long)]
    org: String,
}

/// Lets a member sign the changes below a unit with a key of their own (on the root key's node)
#[derive(Args)]
pub struct UnitKeySet {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    /// The member who holds the key (a member id; never an agent or a node account)
    #[arg(long)]
    account: String,
    /// The key's public key (Ed25519, base64)
    #[arg(long)]
    public_key: String,
    /// The most units below the unit that a version this key signs may have
    #[arg(long)]
    units: u32,
    /// The most agents in the unit and below that a version this key signs may have
    #[arg(long)]
    agents: u32,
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
/// version: for a key that may be lost, until it is removed or set anew
#[derive(Args)]
pub struct UnitKeySuspend {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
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
    let delegation = Delegation {
        unit: id(&args.unit)?,
        account: id(&args.account)?,
        public_key,
        units: args.units,
        agents: args.agents,
    };
    let doc = unit_delegations::set_delegation(node, &id(&args.org)?, delegation)?;
    report(
        format!(
            "{} now signs the changes below unit {} of org {} with key {}",
            args.account,
            args.unit,
            args.org,
            doc.body
                .root
                .delegations
                .iter()
                .find(|one| one.unit.as_str() == args.unit)
                .map_or_else(String::new, |one| one.public_key.fingerprint())
        ),
        &doc,
    );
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

pub fn unit_key_suspend(node: &Node, args: UnitKeySuspend, is_suspended: bool) -> Result<()> {
    unit_delegations::suspend(node, &id(&args.org)?, &id(&args.unit)?, is_suspended)?;
    if is_suspended {
        println!(
            "This node marks nothing the key of unit {} of org {} signs, until `agency unit-key-resume`",
            args.unit, args.org
        );
    } else {
        println!(
            "This node marks what the key of unit {} of org {} signs again",
            args.unit, args.org
        );
    }
    Ok(())
}
