//! `agency timeline send`: what a harness's hooks call with the changes of an agent's timeline. It opens no node: it
//! asks the running node, over loopback as the node's owner or signed with the agent's key, as `agency mcp` does.
use crate::mcp_cli::{keyed_node, loopback_base};
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::{send_timeline, LoopbackNode};
use agency_proto::timeline::BATCH_BYTES;
use agency_proto::Id;
use anyhow::{ensure, Context, Result};
use clap::{Args, Subcommand};
use std::io::Read;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum TimelineCommand {
    /// Sends one batch of the changes of an agent's timeline, read as JSON from standard input (docs/protocol.md,
    /// "Timeline"): what a harness's hooks call
    Send(Send),
}

#[derive(Args)]
pub struct Send {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The agent's name in the team: its runtime name
    #[arg(long = "as")]
    name: String,
    /// Sign with this agent key instead of calling as the node's owner over loopback
    #[arg(long, value_name = "FILE")]
    key: Option<PathBuf>,
    /// The node that runs the team, by the URL it is configured with, when it is not the node of this data directory
    #[arg(long, value_name = "URL", requires = "key")]
    node: Option<String>,
}

/// The batch on `input`: JSON of at most `BATCH_BYTES` bytes.
fn batch(input: impl Read) -> Result<serde_json::Value> {
    let mut bytes = Vec::new();
    input
        .take(BATCH_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .context("cannot read the batch from standard input")?;
    ensure!(
        bytes.len() <= BATCH_BYTES,
        "a batch is at most {BATCH_BYTES} bytes"
    );
    // The parser's words are left out: they can quote what was sent.
    serde_json::from_slice(&bytes)
        .ok()
        .context("standard input is not a JSON batch")
}

pub async fn run(data: &DataDir, command: TimelineCommand) -> Result<()> {
    let TimelineCommand::Send(args) = command;
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let team = Id::parse(&args.team).map_err(anyhow::Error::msg)?;
    let batch = batch(std::io::stdin().lock())?;
    let sent = match &args.key {
        Some(key) => {
            let node = keyed_node(data, key, args.node.as_deref())?;
            send_timeline(&node, &org, &team, &args.name, batch).await
        }
        None => {
            let config = data.load_config().context("cannot read config.json")?;
            ensure!(
                config.local_clients,
                "this node refuses local clients (localClients is false): send with --key"
            );
            let node =
                LoopbackNode::new(loopback_base(&config.listen)?).map_err(anyhow::Error::msg)?;
            send_timeline(&node, &org, &team, &args.name, batch).await
        }
    };
    sent.map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests {
    use super::batch;
    use agency_proto::timeline::BATCH_BYTES;

    #[test]
    fn a_batch_is_json_of_a_bounded_size_and_a_refusal_quotes_none_of_it() {
        assert_eq!(batch(&br#"{"session":"s1"}"#[..]).unwrap()["session"], "s1");
        let long = format!("\"{}\"", "a".repeat(BATCH_BYTES - 2));
        assert!(batch(long.as_bytes()).is_ok());
        let longer = format!("\"{}\"", "a".repeat(BATCH_BYTES - 1));
        let refused = batch(longer.as_bytes()).unwrap_err().to_string();
        assert!(refused.contains("at most"), "{refused}");
        let refused = batch(&b"{\"private words"[..]).unwrap_err();
        assert!(!format!("{refused:#}").contains("private"), "{refused:#}");
    }
}
