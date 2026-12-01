//! `agency progress`: how the org is doing, as a short table or as the JSON `GET /api/orgs/<org>/progress` gives
//! (docs/protocol.md, "Progress"). It opens no node: it asks the running node over loopback, as the node's owner, the
//! way `agency mcp` does, so the node's own numbers are what is printed.
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::{LoopbackNode, NodeCalls};
use agency_proto::funding_overview::NodeFundingState;
use agency_proto::org::printable;
use agency_proto::progress::OrgProgress;
use anyhow::{bail, ensure, Context, Result};
use clap::Args;
use std::fmt::Write;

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

fn hours(seconds: u64) -> String {
    format!("{:.1}h", seconds as f64 / 3600.0)
}

/// The progress as a short table for a person.
pub fn render(progress: &OrgProgress) -> String {
    let mut out = String::new();
    let merged = &progress.merged;
    let _ = writeln!(
        out,
        "{} from {} to {} ({} days)",
        progress.org,
        progress.from.as_str(),
        progress.until.as_str(),
        progress.days
    );
    let _ = writeln!(
        out,
        "Merged: {} (feat {}, fix {}, refactor {}, docs {}, test {}, chore {}, other {}), reverts {}",
        merged.total(),
        merged.feat,
        merged.fix,
        merged.refactor,
        merged.docs,
        merged.test,
        merged.chore,
        merged.other,
        progress.reverts
    );
    let _ = writeln!(out, "Cost: ${:.2}", progress.cost_usd);
    let ratio =
        |value: Option<f64>, text: fn(f64) -> String| value.map_or_else(|| "-".to_owned(), text);
    let _ = writeln!(
        out,
        "Utilization: {}  Cost per feat PR: {}  Cost per PR: {}  Members busy: {}",
        ratio(progress.ratios.utilization, |value| format!(
            "{:.1}%",
            value * 100.0
        )),
        ratio(progress.ratios.cost_per_merged_feat_usd, |value| format!(
            "${value:.2}"
        )),
        ratio(progress.ratios.cost_per_merged_pr_usd, |value| format!(
            "${value:.2}"
        )),
        progress.members_busy
    );
    let _ = writeln!(out, "\nDay         Merged  Reverts  Cost");
    for day in &progress.by_day {
        let _ = writeln!(
            out,
            "{}  {:>6}  {:>7}  ${:.2}",
            day.date.as_str(),
            day.merged.total(),
            day.reverts,
            day.cost_usd
        );
    }
    let _ = writeln!(
        out,
        "\nTeam / member        Busy    Waiting  Idle     Cost     Merged"
    );
    for member in &progress.members {
        let _ = writeln!(
            out,
            "{:<20} {:>7} {:>8} {:>8} {:>8} {:>6}",
            format!("{}/{}", member.team, printable(&member.name)),
            hours(member.busy_seconds),
            hours(member.waiting_seconds),
            hours(member.idle_seconds),
            format!("${:.2}", member.cost_usd),
            member.merged
        );
    }
    let _ = writeln!(out, "\nFunding");
    for entry in &progress.funding.nodes {
        match &entry.state {
            NodeFundingState::Read { sources } => {
                for source in sources {
                    let _ = writeln!(out, "{}", funding_line(progress, &entry.node.label, source));
                }
            }
            NodeFundingState::Unreachable { reason } => {
                let _ = writeln!(
                    out,
                    "{}: not read ({})",
                    entry.node.label,
                    printable(reason)
                );
            }
            NodeFundingState::NotOffered { .. } | NodeFundingState::NotShown => {
                let _ = writeln!(out, "{}: not shown", entry.node.label);
            }
        }
    }
    for gap in &progress.unavailable {
        let _ = writeln!(
            out,
            "\nNo numbers for team {}: {}",
            gap.team,
            printable(&gap.reason)
        );
    }
    out
}

fn funding_line(
    progress: &OrgProgress,
    node: &str,
    source: &agency_proto::funding_overview::FundingCard,
) -> String {
    use agency_proto::client::UsageWindowName::SevenDay;
    let window = source.windows.iter().find(|window| window.name == SevenDay);
    let threshold = progress
        .thresholds
        .iter()
        .find(|one| one.source == source.id)
        .map_or_else(String::new, |one| {
            format!(", threshold {}%", one.seven_day_threshold)
        });
    match window {
        Some(window) => format!(
            "{}/{}: {}% of 7 days{threshold}, resets {}",
            printable(node),
            printable(&source.label),
            window.utilization,
            window.resets_at
        ),
        None => format!(
            "{}/{}: usage unknown",
            printable(node),
            printable(&source.label)
        ),
    }
}
