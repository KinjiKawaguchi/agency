//! `agency root-approvals`: lets the owner's devices approve the changes held for an org's root key, so that this node,
//! the org's root, signs one held change on an approval from one of the owner's devices instead of at this terminal
//! (docs/protocol.md, "An approval of a held change"). Turned on and off here only: no route of the node changes it.
use agency_core::held_approvals;
use agency_core::Node;
use agency_proto::Id;
use anyhow::Result;
use clap::Args;

/// Turns on or off signing the held changes of an org on an approval from one of the owner's devices
#[derive(Args)]
pub struct RootApprovals {
    /// The org
    #[arg(long)]
    org: String,
    /// Turns approvals on: this node then signs a held change on a device's approval, with nobody at this terminal
    #[arg(long, conflicts_with = "off")]
    on: bool,
    /// Turns approvals off: held changes wait for `agency root-sign` again
    #[arg(long)]
    off: bool,
}

/// What turning approvals on means, said before the owner is asked.
pub const ON_WORDS: &str = "With approvals on, this node signs a held change of the org with its root key on an \
approval from one of your devices, with nobody at this terminal. The root key signs without asking for presence, so any \
program that runs as this machine's user can use it, for anything: in strength it is a key in a file. Only a device whose \
key is kept as hardware approves a change that adds a key or lets browsers write; a browser approves aims, targets, \
budgets that go down, and taking browsers out. Each change signed on an approval is told to all your devices.";

pub fn root_approvals(node: &Node, args: RootApprovals) -> Result<()> {
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    if !args.on && !args.off {
        let state = if held_approvals::is_on(node, &org) {
            "on: the root key no longer asks for presence; it signs on a device's approval"
        } else {
            "off: held changes wait for `agency root-sign`"
        };
        println!("Approvals from devices for {org} are {state}.");
        return Ok(());
    }
    if args.off {
        held_approvals::set(node, &org, false)?;
        println!(
            "Approvals from devices for {org} are off: held changes wait for `agency root-sign`."
        );
        return Ok(());
    }
    println!("{ON_WORDS}");
    if !crate::prompt::confirm(&format!("Turn approvals from devices on for {org}?")) {
        println!("Not turned on.");
        return Ok(());
    }
    held_approvals::set(node, &org, true)?;
    println!("Approvals from devices for {org} are on.");
    Ok(())
}
