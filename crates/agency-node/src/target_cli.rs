//! `agency target-set` and `target-clear`: a unit's targets, the value a KPI of the org should reach by a date
//! (docs/protocol.md, "A unit's targets"), changed on the root key's node.
use agency_core::targets;
use agency_core::Node;
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use agency_proto::Id;
use anyhow::Result;
use clap::Args;

fn id(raw: &str) -> Result<Id> {
    Id::parse(raw).map_err(anyhow::Error::msg)
}

/// Gives a unit a target for a KPI of the org, or a new value or date for the one it has (on the root key's node)
#[derive(Args)]
pub struct TargetSet {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    #[arg(long)]
    kpi: String,
    /// In the KPI's own unit, as a decimal text: `41.5`, `-3`, `1200` (no leading zero, no trailing zero after the point)
    #[arg(long, allow_hyphen_values = true)]
    value: String,
    /// The date the value should be reached by, YYYY-MM-DD
    #[arg(long)]
    by: String,
}

/// Takes a unit's target for a KPI out (on the root key's node)
#[derive(Args)]
pub struct TargetClear {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    #[arg(long)]
    kpi: String,
}

pub fn target_set(node: &Node, args: TargetSet) -> Result<()> {
    let value = TargetValue::parse(&args.value).map_err(anyhow::Error::msg)?;
    let by = Date::parse(&args.by).map_err(anyhow::Error::msg)?;
    let target = Target::new(id(&args.kpi)?, value, by);
    let doc = targets::set(node, &id(&args.org)?, &id(&args.unit)?, target)?;
    println!(
        "Unit {} of org {} now has the target {} for {} by {} (version {})",
        args.unit, args.org, args.value, args.kpi, args.by, doc.body.version
    );
    Ok(())
}

pub fn target_clear(node: &Node, args: TargetClear) -> Result<()> {
    let doc = targets::clear(node, &id(&args.org)?, &id(&args.unit)?, &id(&args.kpi)?)?;
    println!(
        "Took the target for {} off unit {} of org {} (version {})",
        args.kpi, args.unit, args.org, doc.body.version
    );
    Ok(())
}
