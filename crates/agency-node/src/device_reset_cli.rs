//! `agency device-reset`: the root's node removes every device of a person none of whose devices can sign any more, in
//! one version the root key signs (docs/protocol.md, "A person whose every device is lost"). The person then adds a
//! first device with their account key.
use agency_core::Node;
use agency_proto::Id;
use anyhow::Result;
use clap::Args;

/// Removes every device of a member of an org and revokes their keys, in one version the root key signs (on the root
/// key's node); the person then adds a first device with their account key. Lists the devices and asks first, unless
/// --yes. A key revoked here can never sign again: a device found afterwards cannot be used, and a new key is added
#[derive(Args)]
pub struct DeviceReset {
    #[arg(long)]
    org: String,
    #[arg(long)]
    member: String,
    /// Does not ask before it signs
    #[arg(long)]
    yes: bool,
}

pub fn device_reset(node: &Node, args: DeviceReset) -> Result<()> {
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let member = Id::parse(&args.member).map_err(anyhow::Error::msg)?;
    agency_node::device_reset_flow::reset(
        node,
        &org,
        &member,
        !args.yes,
        || crate::prompt::confirm("Remove them?"),
        |line| println!("{line}"),
    )?;
    Ok(())
}
