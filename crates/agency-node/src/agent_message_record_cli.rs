//! `agency agent-message-record`: the record this node keeps of an agent message it took for one of its teams, for the
//! team's runtime to check a message it holds against before it hands it to the agent (docs/protocol.md, "Agent
//! messages"). It reads the file only, so it needs neither a running node nor the account key, and it answers on a node
//! that refuses local clients too.
use agency_adapters::files::DataDir;
use agency_core::agent_messages::TakenRecord;
use agency_proto::{EnvelopeId, Id};
use anyhow::{anyhow, Result};
use clap::Args;
use serde::Serialize;

#[derive(Args)]
pub struct AgentMessageRecordArgs {
    /// The org
    #[arg(long)]
    org: String,
    /// The addressee's team, which runs on this node
    #[arg(long)]
    team: String,
    /// The agent message's id: 32 lowercase hex characters
    #[arg(long)]
    id: String,
}

/// What is printed, as one line of JSON: the record, or `null` when this node keeps none of that id.
#[derive(Serialize)]
struct Printed {
    record: Option<Record>,
}

/// The record as the runtime reads it. Its shape is the promise to the runtime, whatever the store's own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    id: EnvelopeId,
    from_team: Id,
    from: String,
    to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_sha256: Option<String>,
    taken_at: String,
    is_handed: bool,
    is_refused: bool,
}

impl From<TakenRecord> for Record {
    fn from(record: TakenRecord) -> Self {
        Self {
            id: record.id,
            from_team: record.from_team,
            from: record.from,
            to: record.to,
            at: record.at,
            text_sha256: record.text_sha256,
            taken_at: record.taken_at,
            is_handed: record.is_handed,
            is_refused: record.is_refused,
        }
    }
}

/// Prints the record, or `{"record":null}`. A file that cannot be read is an error (exit 1), never `null`: the runtime
/// then waits, where `null` refuses the message.
pub fn run(data: &DataDir, args: &AgentMessageRecordArgs) -> Result<()> {
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let team = Id::parse(&args.team).map_err(anyhow::Error::msg)?;
    let id = EnvelopeId::try_from(args.id.clone()).map_err(|error| anyhow!(error.0))?;
    let record = data
        .agent_message_record(&org, &team, &id)
        .map_err(anyhow::Error::msg)?;
    let printed = Printed {
        record: record.map(Record::from),
    };
    println!("{}", serde_json::to_string(&printed)?);
    Ok(())
}
