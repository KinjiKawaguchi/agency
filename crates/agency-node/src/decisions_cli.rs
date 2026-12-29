//! `agency decisions`: the lasting record of the decisions this node applied to a team it runs.
use agency_core::applied_decisions::{applied_decisions, RecordQuery};
use agency_core::{ErrorKind, Node};
use agency_proto::applied_decisions::AppliedDecision;
use agency_proto::org::printable;
use agency_proto::{clock, Id};
use anyhow::{bail, Result};
use clap::Args;

/// Lists the decisions this node applied to a team it runs, oldest first: when, what kind, which request, who decided,
/// from which device, and whom it answered for. A line holds what was said only when `audit.keepText` is on
#[derive(Args)]
pub struct Decisions {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// Only the decisions applied at or after this time (RFC 3339, such as 2026-11-01T00:00:00Z)
    #[arg(long)]
    since: Option<String>,
    /// One JSON object per decision, one per line
    #[arg(long)]
    json: bool,
}

fn line(entry: &AppliedDecision) -> String {
    let answered = match &entry.answered_for {
        Some(party) => format!(", answering for {party}"),
        None => String::new(),
    };
    let said = match (&entry.text, &entry.choice) {
        (None, None) => String::new(),
        (text, choice) => format!(
            ": {}{}",
            choice
                .as_deref()
                .map(|choice| format!("[{}] ", printable(choice)))
                .unwrap_or_default(),
            printable(text.as_deref().unwrap_or_default()),
        ),
    };
    format!(
        "{} {} {} by {} from device {}{answered}{said}",
        entry.applied_at,
        format!("{:?}", entry.kind).to_lowercase(),
        printable(&entry.target),
        entry.member,
        entry.device,
    )
}

pub fn decisions(node: &Node, args: Decisions) -> Result<()> {
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let team = Id::parse(&args.team).map_err(anyhow::Error::msg)?;
    let since = match args.since.as_deref() {
        None => None,
        Some(raw) => match clock::parse(raw) {
            Some(at) => Some(at),
            None => bail!("--since must be an RFC 3339 time, such as 2026-11-01T00:00:00Z"),
        },
    };
    let record = match applied_decisions(node, &org, &team, &RecordQuery::all(since)) {
        Ok(record) => record,
        Err(error) if error.kind == ErrorKind::NotFound => {
            bail!("this node does not run {org}/{team}, so it keeps no record of its decisions")
        }
        Err(error) => return Err(error.into()),
    };
    for entry in &record.entries {
        if args.json {
            println!("{}", serde_json::to_string(entry)?);
        } else {
            println!("{}", line(entry));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::{EnvelopeId, EnvelopeKind};

    fn entry() -> AppliedDecision {
        AppliedDecision {
            id: EnvelopeId::from_bytes([1; 16]),
            applied_at: "2026-11-24T12:00:05Z".into(),
            asked_at: None,
            kind: EnvelopeKind::Answer,
            target: "r-1".into(),
            member: Id::parse("alice").unwrap(),
            device: Id::parse("d-a652124afda7").unwrap(),
            answered_for: None,
            text: None,
            choice: None,
        }
    }

    #[test]
    fn a_line_says_who_decided_what_from_which_device_and_nothing_of_what_was_said() {
        assert_eq!(
            line(&entry()),
            "2026-11-24T12:00:05Z answer r-1 by alice from device d-a652124afda7"
        );
    }

    #[test]
    fn a_line_names_the_party_answered_for_and_prints_what_was_said_safely() {
        let said = AppliedDecision {
            answered_for: Some(Id::parse("carol").unwrap()),
            text: Some("Ship it.\u{1b}[31m".into()),
            choice: Some("approve".into()),
            ..entry()
        };
        assert_eq!(
            line(&said),
            "2026-11-24T12:00:05Z answer r-1 by alice from device d-a652124afda7, answering for carol: [approve] Ship it.?[31m"
        );
    }
}
