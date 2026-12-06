//! `agency diagnostics`: lists the last crashes and hangs the owner's apps reported to this node. It reads the files
//! of the data directory only, so it needs neither a running node nor the account key.
use agency_adapters::diagnostics::FileDiagnostics;
use agency_adapters::files::DataDir;
use agency_core::ports::DiagnosticStore;
use agency_proto::clock::OffsetDateTime;
use agency_proto::diagnostics::{DiagnosticKind, StoredDiagnostic};
use anyhow::Result;
use clap::Args;
use std::io::Write;

#[derive(Args)]
pub struct DiagnosticsArgs {
    /// How many of the last diagnostics to print, oldest first
    #[arg(long, default_value_t = 20)]
    last: usize,
    /// Print each diagnostic as it is in the file (JSON, one on each line), for `jq`
    #[arg(long)]
    json: bool,
}

fn kind_name(kind: DiagnosticKind) -> &'static str {
    match kind {
        DiagnosticKind::Crash => "crash",
        DiagnosticKind::Hang => "hang",
        DiagnosticKind::CpuException => "cpuException",
        DiagnosticKind::DiskWrite => "diskWrite",
    }
}

/// A line for a person: when it was received, the kind, the app and the system it ran on, and the top frame.
fn describe(kept: &StoredDiagnostic) -> String {
    let top = kept.payload.frames.first().map_or_else(
        || "no frames".to_owned(),
        |frame| format!("{}+{}", frame.binary, frame.offset),
    );
    format!(
        "{} {:<12} {} ({}) on {} {}: {}",
        kept.received_at,
        kind_name(kept.payload.kind),
        kept.app.version,
        kept.app.build,
        kept.os,
        serde_json::to_value(kept.device_class)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
        top
    )
}

fn lines(data: &DataDir, args: &DiagnosticsArgs, now: OffsetDateTime) -> Vec<String> {
    FileDiagnostics::new(data.root())
        .last(now, args.last)
        .iter()
        .map(|kept| {
            if args.json {
                serde_json::to_string(kept).expect("a stored diagnostic is plain data")
            } else {
                describe(kept)
            }
        })
        .collect()
}

/// Prints the lines. A reader that stops early (a pipe that closes) is not an error.
pub fn run(data: &DataDir, args: &DiagnosticsArgs) -> Result<()> {
    let mut out = std::io::stdout().lock();
    for line in lines(data, args, OffsetDateTime::now_utc()) {
        if writeln!(out, "{line}").is_err() {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::clock::parse;
    use agency_proto::diagnostics::DiagnosticReport;

    const SAMPLE: &str = include_str!("../../../testdata/diagnostics.sample.json");

    fn stored(received_at: &str, hang_ms: u64) -> StoredDiagnostic {
        let report: DiagnosticReport = serde_json::from_str(SAMPLE).unwrap();
        let mut payload = report.payloads[1].clone();
        payload.hang_ms = Some(hang_ms);
        StoredDiagnostic {
            received_at: received_at.to_owned(),
            client: report.client,
            app: report.app,
            os: report.os,
            device_class: report.device_class,
            payload,
        }
    }

    #[test]
    fn it_prints_the_last_ones_oldest_first_as_lines_or_as_json() {
        let dir = tempfile::tempdir().unwrap();
        let now = parse("2026-12-04T12:00:00Z").unwrap();
        let data = DataDir::new(dir.path().to_owned());
        let store = FileDiagnostics::new(dir.path());
        store
            .append(
                now,
                (1..=3).map(|n| stored("2026-12-04T12:00:00Z", n)).collect(),
            )
            .unwrap();
        let plain = lines(
            &data,
            &DiagnosticsArgs {
                last: 2,
                json: false,
            },
            now,
        );
        assert_eq!(plain.len(), 2);
        assert_eq!(
            plain[0],
            "2026-12-04T12:00:00Z hang         0.5.0 (412) on iOS 26.1 iPhone: AgencyUI+4096"
        );
        let json = lines(
            &data,
            &DiagnosticsArgs {
                last: 10,
                json: true,
            },
            now,
        );
        assert_eq!(json.len(), 3);
        let first: StoredDiagnostic = serde_json::from_str(&json[0]).unwrap();
        assert_eq!(first.payload.hang_ms, Some(1));
        assert!(lines(
            &data,
            &DiagnosticsArgs {
                last: 0,
                json: false
            },
            now
        )
        .is_empty());
    }

    #[test]
    fn a_node_with_none_prints_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        let now = parse("2026-12-04T12:00:00Z").unwrap();
        assert!(lines(
            &data,
            &DiagnosticsArgs {
                last: 20,
                json: false
            },
            now
        )
        .is_empty());
    }
}
