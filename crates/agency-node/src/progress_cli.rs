//! `agency progress`: how the org is doing, as a short table or as the JSON `GET /api/orgs/<org>/progress` gives
//! (docs/protocol.md, "Progress"). It opens no node: it asks the running node over loopback, as the node's owner, the
//! way `agency mcp` does, so the node's own numbers are what is printed.
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::{LoopbackNode, NodeCalls};
use agency_node::progress_table::render;
use agency_proto::org::printable;
use agency_proto::progress::OrgProgress;
use anyhow::{bail, ensure, Context, Result};
use clap::Args;

/// Prints how the org is doing over the last days: what shipped, what the members put in, the ratios between them, and
/// where each funding source stands. The node must be running, and it must be the owner's
#[derive(Args)]
pub struct Progress {
    #[arg(long)]
    org: String,
    /// How many days back, 1 to 90 (default 7)
    #[arg(long)]
    days: Option<u32>,
    /// Print the answer as JSON, as the route gives it
    #[arg(long)]
    json: bool,
}

pub async fn run(data: &DataDir, args: Progress) -> Result<()> {
    let config = data.load_config().context("cannot read config.json")?;
    ensure!(
        config.local_clients,
        "this node refuses local clients (localClients is false), so this machine cannot read its progress"
    );
    let base = crate::mcp_cli::loopback_base(&config.listen)?;
    let node = LoopbackNode::new(base.clone()).map_err(anyhow::Error::msg)?;
    let query = args
        .days
        .map_or_else(String::new, |days| format!("?days={days}"));
    let org = agency_proto::Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let answer = node
        .get(&format!("/api/orgs/{org}/progress{query}"))
        .await
        .map_err(|reason| anyhow::anyhow!("the node is not running at {base}: {reason}"))?;
    if answer.status != 200 {
        let why = answer.body["error"].as_str().unwrap_or("no reason given");
        bail!("the node refused ({}): {}", answer.status, printable(why));
    }
    if args.json {
        println!("{}", serde_json::to_string_pretty(&answer.body)?);
        return Ok(());
    }
    let progress: OrgProgress = serde_json::from_value(answer.body)
        .context("the node's answer is not a progress; is it an older node?")?;
    print!("{}", render(&progress));
    Ok(())
}
