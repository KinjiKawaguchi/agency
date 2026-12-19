//! `agency funding`: which funding source an agent session runs on, and who may read this node's funding. The harness
//! that launches the sessions calls `list` and `pick` and sets the printed `env` for the session; the owner runs
//! `allow`, `disallow` and `readers`. They read the configuration, the usage files and the org definitions only, so
//! they need neither a running node nor the account key, and print no secret.
use agency_adapters::files::DataDir;
use agency_adapters::funding::UsageFiles;
use agency_core::config::Tool;
use agency_core::federation_config::FundingReader;
use agency_core::funding_forecast::{forecast, Ask};
use agency_core::funding_pick::{list, pick, PickState};
use agency_core::ports::{ConfigStore, OrgStore};
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::org::{printable, OrgDefinition, Person, Role};
use agency_proto::Id;
use anyhow::{Context, Result};
use clap::{Subcommand, ValueEnum};

#[derive(Clone, Copy, ValueEnum)]
pub enum ToolArg {
    Claude,
    Codex,
}

impl From<ToolArg> for Tool {
    fn from(tool: ToolArg) -> Self {
        match tool {
            ToolArg::Claude => Tool::Claude,
            ToolArg::Codex => Tool::Codex,
        }
    }
}

#[derive(Subcommand)]
pub enum FundingCommand {
    /// Lists the funding sources that sessions can run on, in order of preference, as JSON: the
    /// `env` to set for a session on each, and its threshold
    List {
        #[arg(long, value_enum)]
        tool: Option<ToolArg>,
    },
    /// Picks the source for a new session as JSON (`state` `ok`, `unknown`, `overThreshold`, or
    /// `none`, with the `source` and `env` unless `none`). Exits with 3 for `none`
    Pick {
        #[arg(long, value_enum)]
        tool: ToolArg,
    },
    /// Forecasts each source with a collector as JSON: its use now, its rate over the last hours, when it
    /// resets, when it would reach its threshold at that rate (before or after the reset), and, for a source
    /// with `--running`, how many sessions it can carry until the reset
    Forecast {
        #[arg(long, value_enum)]
        tool: Option<ToolArg>,
        /// How many hours back the rate looks (1 to 168)
        #[arg(long, default_value_t = 6, value_parser = clap::value_parser!(u32).range(1..=168))]
        hours: u32,
        /// How many sessions ran on a source over those hours, as `<source>=<n>`, once for each source: one session
        /// is taken to use the rate over `n`, so give the number that did the work the rate was measured on
        #[arg(long, value_name = "SOURCE=N", value_parser = running_of)]
        running: Vec<(String, u32)>,
        /// The members that ran, from the harness's list (`scrum member list --json`) in this file, or `-` for the
        /// standard input: each member whose `running` is true, whose `standby` is null, and that has a `source` counts for that source.
        /// Sources this node does not have are left out; naming one in `--running` as well is refused. The list is who
        /// runs now and `--running` is who ran over the `--hours`: after members start or stop, shorten `--hours` or
        /// give the counts with `--running`
        #[arg(long, value_name = "FILE")]
        running_from: Option<String>,
    },
    /// Lets a member of an org read this node's funding (its sources' usage, never how it reaches them), signing
    /// with the account key the org's definition gives them now; a later change of key needs `allow` again
    Allow {
        #[arg(long)]
        org: String,
        #[arg(long)]
        member: String,
    },
    /// Stops a member of an org from reading this node's funding
    Disallow {
        #[arg(long)]
        org: String,
        #[arg(long)]
        member: String,
    },
    /// Lists who may read this node's funding, and whether each one's key is still the one the org gives them
    Readers,
}

/// `<source>=<n>` of `--running`: a source id and how many sessions run on it.
fn running_of(text: &str) -> Result<(String, u32), String> {
    let (source, count) = text
        .split_once('=')
        .ok_or_else(|| format!("{text:?} is not <source>=<n>"))?;
    let count = count
        .parse()
        .map_err(|_| format!("{count:?} is not a number of sessions"))?;
    Ok((source.to_owned(), count))
}

/// The sessions of each source, once: a source named twice is a mistake, and no count is taken to be the right one.
/// The harness's list adds the sources this node has; the others are the sources of another node.
fn counts(
    named: &[(String, u32)],
    list: Option<&str>,
    sources: &[agency_core::config::FundingConfig],
) -> Result<std::collections::BTreeMap<String, u32>> {
    let mut counts = std::collections::BTreeMap::new();
    for (source, count) in named {
        if counts.insert(source.clone(), *count).is_some() {
            anyhow::bail!("--running names \"{source}\" twice");
        }
    }
    if let Some(list) = list {
        let text = read_list(list)?;
        let found = crate::funding_members::running_by_source(&text).map_err(anyhow::Error::msg)?;
        for (source, count) in found {
            if !sources.iter().any(|one| one.id.as_str() == source) {
                continue;
            }
            if counts.insert(source.clone(), count).is_some() {
                anyhow::bail!(
                    "\"{source}\" is in --running and in the list of --running-from; name it in one"
                );
            }
        }
    }
    Ok(counts)
}

/// The list of members in the file `from`, or on the standard input for `-`.
fn read_list(from: &str) -> Result<String> {
    if from == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .context("cannot read the list of members from the standard input")?;
        return Ok(text);
    }
    std::fs::read_to_string(from).with_context(|| format!("cannot read the list of members {from}"))
}

/// Prints the answer. Whether the answer is `none`, for the exit status.
pub fn run(data: &DataDir, command: &FundingCommand) -> Result<bool> {
    match command {
        FundingCommand::Allow { org, member } => return allow(data, org, member).map(|()| false),
        FundingCommand::Disallow { org, member } => {
            return disallow(data, org, member).map(|()| false)
        }
        FundingCommand::Readers => return readers(data).map(|()| false),
        FundingCommand::List { .. }
        | FundingCommand::Pick { .. }
        | FundingCommand::Forecast { .. } => {}
    }
    let config = data.load_config().context("cannot read config.json")?;
    // The thresholds the home org's definition gives this node, when it gives one (agency#4633).
    let entry = agency_core::own_node::load_own_entry(&config, data)
        .map_err(|error| anyhow::anyhow!(error.message))
        .context("cannot read the home org's definition")?;
    let sources = agency_core::own_node::funding_sources(&config, entry.as_ref());
    match command {
        FundingCommand::List { tool } => {
            let usage = UsageFiles::new(data.root().to_owned());
            let now = OffsetDateTime::now_utc();
            let listed =
                list(&sources, &usage, tool.map(Tool::from), now).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&listed)?);
            Ok(false)
        }
        FundingCommand::Pick { tool } => {
            let usage = UsageFiles::new(data.root().to_owned());
            let now = OffsetDateTime::now_utc();
            let picked = pick(&sources, &usage, (*tool).into(), now).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&picked)?);
            Ok(picked.state == PickState::None)
        }
        FundingCommand::Forecast {
            tool,
            hours,
            running,
            running_from,
        } => {
            let usage = UsageFiles::new(data.root().to_owned());
            let ask = Ask {
                tool: tool.map(Tool::from),
                lookback: Duration::hours(i64::from(*hours)),
                running: counts(running, running_from.as_deref(), &config.funding)?,
            };
            let now = OffsetDateTime::now_utc();
            let forecasted = forecast(&sources, &usage, &ask, now).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&forecasted)?);
            Ok(false)
        }
        FundingCommand::Allow { .. }
        | FundingCommand::Disallow { .. }
        | FundingCommand::Readers => {
            unreachable!("answered above")
        }
    }
}

/// What a running node does with a change made here: it takes it at its next write of the configuration.
const TAKEN_LATER: &str =
    "A running node takes this at its next write of config.json; restart it to take it now.";

fn ids(org: &str, member: &str) -> Result<(Id, Id)> {
    let org = Id::parse(org).map_err(|_| anyhow::anyhow!("{org:?} is not an org id"))?;
    let member = Id::parse(member).map_err(|_| anyhow::anyhow!("{member:?} is not a member id"))?;
    Ok((org, member))
}

/// The member `id` of `definition`, with a key that is not revoked.
fn person<'a>(definition: &'a OrgDefinition, id: &Id) -> Option<&'a Person> {
    definition.people.iter().find(|one| {
        &one.id == id
            && one
                .public_key
                .as_ref()
                .is_some_and(|key| !definition.revoked.contains(key))
    })
}

/// The fingerprint `allow` pins for `member` of `org`: the account key of a person who reads as a person.
fn pinned_key(data: &DataDir, org: &Id, member: &Id) -> Result<(String, String)> {
    let doc = data
        .load_org(org)?
        .ok_or_else(|| anyhow::anyhow!("this node has no org {org}"))?;
    let person = person(&doc.body, member)
        .ok_or_else(|| anyhow::anyhow!("{org} has no member {member} with an account key"))?;
    if person.is_node() {
        anyhow::bail!("{member} is an account that only hosts teams: it reads no funding");
    }
    if person.role == Role::Answerer {
        anyhow::bail!("{member} only answers in {org}: an answerer reads no funding");
    }
    let key = person.public_key.as_ref().expect("a person with a key");
    Ok((key.fingerprint(), printable(&person.label)))
}

fn allow(data: &DataDir, org: &str, member: &str) -> Result<()> {
    let (org, member) = ids(org, member)?;
    let (key, label) = pinned_key(data, &org, &member)?;
    edit(data, |readers| {
        readers.retain(|one| !(one.org == org && one.member == member));
        readers.push(FundingReader::new(org.clone(), member.clone(), key.clone()));
    })?;
    println!("{label} ({member} in {org}, key {key}) may read this node's funding. {TAKEN_LATER}");
    Ok(())
}

fn disallow(data: &DataDir, org: &str, member: &str) -> Result<()> {
    let (org, member) = ids(org, member)?;
    let mut removed = false;
    edit(data, |readers| {
        let before = readers.len();
        readers.retain(|one| !(one.org == org && one.member == member));
        removed = readers.len() < before;
    })?;
    if removed {
        println!("{member} in {org} may no longer read this node's funding. {TAKEN_LATER}");
    } else {
        println!("{member} in {org} was not allowed to read this node's funding.");
    }
    Ok(())
}

/// Changes `federation.fundingReaders` under the configuration's lock, waiting for another command that holds it.
fn edit(data: &DataDir, change: impl FnOnce(&mut Vec<FundingReader>)) -> Result<()> {
    let _lock = data
        .lock_config(true)?
        .ok_or_else(|| anyhow::anyhow!("config.json is being changed; try again in a moment"))?;
    let mut config = data.load_config().context("cannot read config.json")?;
    change(&mut config.federation.funding_readers);
    config
        .federation
        .check(&config.url)
        .map_err(anyhow::Error::msg)?;
    data.save_config(&config)?;
    Ok(())
}

fn readers(data: &DataDir) -> Result<()> {
    let config = data.load_config().context("cannot read config.json")?;
    let listed = &config.federation.funding_readers;
    if listed.is_empty() {
        println!("No one may read this node's funding (agency funding allow --org <org> --member <member>).");
    }
    for one in listed {
        let found = data
            .load_org(&one.org)?
            .and_then(|doc| person(&doc.body, &one.member).cloned());
        let line = match found {
            None => format!(
                "{} in {}: not a member with a key now; reads nothing",
                one.member, one.org
            ),
            Some(person) => {
                let now = person.public_key.as_ref().map(|key| key.fingerprint());
                let state = if now.as_deref() == Some(one.key.as_str()) {
                    "the key is the member's"
                } else {
                    "the member's key changed: run allow again"
                };
                let label = printable(&person.label);
                format!(
                    "{label} ({} in {}), key {}: {state}",
                    one.member, one.org, one.key
                )
            }
        };
        println!("{line}");
    }
    Ok(())
}
