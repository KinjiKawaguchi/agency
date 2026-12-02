//! `agency plan-suggest`: the plan each team would have if it started from what the node measured (docs/install.md).
//! It opens no node: it asks the running node over loopback, as the node's owner, the way `agency progress` does, and
//! writes nothing.
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::{LoopbackNode, NodeCalls};
use agency_node::plan_suggest::{render, suggested_plans};
use agency_proto::effort::Effort;
use agency_proto::org::printable;
use anyhow::{bail, ensure, Context, Result};
use clap::Args;

/// Prints, for each team of an org, the split of its cost by work type in whole percents and a weekly budget (the
/// average of the period plus a margin), with the `agency team-plan` lines that would sign them. Nothing is signed or
/// written. The node must be running, and it must be the owner's
#[derive(Args)]
pub struct PlanSuggest {
    #[arg(long)]
    org: String,
    /// How many days to average, 1 to 90 (default 28)
    #[arg(long, default_value_t = 28, value_parser = clap::value_parser!(u32).range(1..=90))]
    days: u32,
    /// How much more than the average the weekly budget is, in percent (default 25)
    #[arg(long, default_value_t = 25, value_parser = clap::value_parser!(u32).range(0..=1000))]
    margin_percent: u32,
    /// Print the plans as JSON, which `agency team-plan --from -` reads, instead of the table
    #[arg(long)]
    json: bool,
}

pub async fn run(data: &DataDir, args: PlanSuggest) -> Result<()> {
    let config = data.load_config().context("cannot read config.json")?;
    ensure!(
        config.local_clients,
        "this node refuses local clients (localClients is false), so this machine cannot read its effort"
    );
    let base = crate::mcp_cli::loopback_base(&config.listen)?;
    let node = LoopbackNode::new(base.clone()).map_err(anyhow::Error::msg)?;
    let org = agency_proto::Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let answer = node
        .get(&format!("/api/orgs/{org}/effort?days={}", args.days))
        .await
        .map_err(|reason| anyhow::anyhow!("the node is not running at {base}: {reason}"))?;
    if answer.status == 404 {
        bail!("the node does not serve the effort (it needs the `effort` capability); is it an older node?");
    }
    if answer.status != 200 {
        let why = answer.body["error"].as_str().unwrap_or("no reason given");
        bail!("the node refused ({}): {}", answer.status, printable(why));
    }
    let effort: Effort = serde_json::from_value(answer.body)
        .context("the node's answer is not an effort; is it an older node?")?;
    if args.json {
        let plans = suggested_plans(&org, &effort, args.margin_percent);
        println!("{}", serde_json::to_string_pretty(&plans)?);
        return Ok(());
    }
    print!("{}", render(org.as_str(), &effort, args.margin_percent));
    Ok(())
}
