//! `agency`: the CLI of Agency's node. Creates a node and orgs, invites, joins, adds devices, decides, and serves.
//! Each area's subcommands and handlers are in their own module; this file parses the command line and hands
//! each command to its module.
use agency_node::page_check;

mod agent_key_cli;
mod agent_message_cli;
mod agent_message_record_cli;
mod agent_verdict_cli;
mod audit_cli;
mod budget_cli;
mod claim_cli;
mod decide_cli;
mod decisions_cli;
mod dept_cli;
mod device_cli;
mod device_reset_cli;
mod diagnostics_cli;
mod directory_cli;
mod funding_cli;
mod funding_members;
mod init_cli;
mod invite_cli;
mod key_file;
mod kpi_cli;
mod logs_cli;
mod mcp_cli;
mod member_cli;
mod metrics_cli;
mod node_proof_cli;
mod org_cli;
mod org_forget_cli;
mod outcome_cli;
mod peer_cli;
mod plan_suggest_cli;
mod progress_cli;
mod prompt;
mod recovery_cli;
mod root_approvals_cli;
mod root_sign_cli;
mod seat_cli;
mod seen_cli;
mod serve_cli;
mod status_cli;
mod talk_check_cli;
mod talk_custody_cli;
mod target_cli;
mod team_cli;
mod team_parties_cli;
mod timeline_cli;
mod unit_agent_key_cli;
mod unit_cli;
mod unit_holder_cli;
mod unit_key_cli;

use agency_adapters::files::DataDir;
use agency_node::Overrides;
use agency_proto::Id;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "agency",
    version = agency_node::build_info::VERSION_LINE,
    about = "Agency's node: runs organizations of AI agents and people across many machines"
)]
struct Cli {
    /// The data directory (default: $AGENCY_DIR or ~/.agency)
    #[arg(long, global = true)]
    dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Init(init_cli::Init),
    OrgCreate(org_cli::OrgCreate),
    OrgForget(org_forget_cli::OrgForget),
    TeamAdd(team_cli::TeamAdd),
    DeptAdd(dept_cli::DeptAdd),
    DeptSet(dept_cli::DeptSet),
    DeptRemove(dept_cli::DeptRemove),
    OrgShape(unit_cli::OrgShape),
    OrgApply(unit_cli::OrgApply),
    UnitAdd(unit_cli::UnitAdd),
    UnitSet(unit_cli::UnitSet),
    TalkCustody(talk_custody_cli::TalkCustody),
    UnitBudget(unit_cli::UnitBudgetArgs),
    UnitRemove(unit_cli::UnitRemove),
    AgentAdd(unit_cli::AgentAdd),
    AgentSet(unit_cli::AgentSet),
    AgentRemove(unit_cli::AgentRemove),
    OrgHead(unit_cli::OrgHead),
    SequencerKeySet(unit_key_cli::SequencerKeySet),
    UnitKeySet(unit_key_cli::UnitKeySet),
    UnitKeyRemove(unit_key_cli::UnitKeyRemove),
    UnitKeySuspend(unit_key_cli::UnitKeySuspend),
    /// Lets the root's node mark what a suspended unit's key signs again
    UnitKeyResume(unit_key_cli::UnitKeySuspend),
    UnitKeyCreate(unit_holder_cli::UnitKeyCreate),
    UnitTakeBack(unit_key_cli::UnitTakeBack),
    UnitApply(unit_holder_cli::UnitApply),
    Directory(directory_cli::DirectoryArgs),
    SeatAdd(seat_cli::SeatAdd),
    SeatSet(seat_cli::SeatSet),
    SeatRemove(seat_cli::SeatRemove),
    Audit(audit_cli::Audit),
    MemberRemove(member_cli::MemberRemove),
    MemberSet(member_cli::MemberSet),
    GuestRemove(member_cli::GuestRemove),
    Guests(member_cli::Guests),
    SeatMerge(seat_cli::SeatMerge),
    SeatInvite(claim_cli::SeatInvite),
    /// Lists the claims of seats that a person's browser redeemed and that wait for you to confirm
    Claims,
    ClaimConfirm(claim_cli::ClaimConfirm),
    ClaimReject(claim_cli::ClaimReject),
    ExternalAdd(seat_cli::ExternalAdd),
    ExternalSet(seat_cli::ExternalSet),
    ExternalRemove(seat_cli::ExternalRemove),
    TeamDept(dept_cli::TeamDept),
    TeamPlan(dept_cli::TeamPlanArgs),
    OutcomeAdd(outcome_cli::OutcomeAdd),
    OutcomeList(outcome_cli::OutcomeList),
    KpiAdd(kpi_cli::KpiAdd),
    KpiSet(kpi_cli::KpiSet),
    NodeProof(node_proof_cli::NodeProofSet),
    KpiRemove(kpi_cli::KpiRemove),
    PlanAim(kpi_cli::PlanAim),
    PlanUnaim(kpi_cli::PlanUnaim),
    TargetSet(target_cli::TargetSet),
    TargetClear(target_cli::TargetClear),
    TeamParties(team_parties_cli::TeamParties),
    TeamSet(team_cli::TeamSet),
    TeamRemove(team_cli::TeamRemove),
    RootSign(root_sign_cli::RootSign),
    RootApprovals(root_approvals_cli::RootApprovals),
    RootRecovery(recovery_cli::RootRecovery),
    RootRecover(recovery_cli::RootRecover),
    RootCancelRecovery(recovery_cli::RootCancelRecovery),
    RootRotate(org_cli::RootRotate),
    TeamMove(team_cli::TeamMove),
    Invite(invite_cli::Invite),
    Invites(invite_cli::Invites),
    InviteRevoke(invite_cli::InviteRevoke),
    Join(invite_cli::Join),
    DeviceAdd(device_cli::DeviceAdd),
    DeviceReset(device_reset_cli::DeviceReset),
    Decide(decide_cli::Decide),
    Decisions(decisions_cli::Decisions),
    /// Re-reads the replicas once and retries the outbox once
    Sync,
    /// Shows this node: its account, orgs, hosted teams, and outbox
    Status,
    /// Prints the public key the node proves its calls that change a team's work with, for the harness's `runtime.nodeProof.key`
    RuntimeProofKey,
    TalkCheck(talk_check_cli::TalkCheck),
    /// Tells the program that launches agent sessions which funding source to run on, and sets who may read this node's funding (reads no key)
    Funding {
        #[command(subcommand)]
        command: funding_cli::FundingCommand,
    },
    Budget(budget_cli::Budget),
    Mcp(mcp_cli::Mcp),
    /// Agent keys: `new` makes one where an agent runs; `add`, `list` and `revoke` are the node owner's grants of
    /// keys to agents of the teams this node runs (reads no key and needs no running node)
    AgentKey {
        #[command(subcommand)]
        command: agent_key_cli::AgentKeyCommand,
    },
    /// Prints this node's record of an agent message it took for one of its teams (its sender, addressee, time and the SHA-256 of its text), as JSON, for the team's runtime to check a message against; reads no key and needs no running node
    AgentMessageRecord(agent_message_record_cli::AgentMessageRecordArgs),
    /// Prints the node's log (logs/node.jsonl and the closed files), oldest first, filtered; reads no key and needs no running node
    Logs(logs_cli::LogsArgs),
    /// Prints the last crashes and hangs the owner's apps reported to this node, oldest first; reads no key and needs no running node
    Diagnostics(diagnostics_cli::DiagnosticsArgs),
    /// Prints the node's own measurements (how long routes and calls take) as a table, from the files in the data directory; reads no key and needs no running node
    Metrics(metrics_cli::MetricsArgs),
    Progress(progress_cli::Progress),
    /// An agent's timeline: what a harness's hooks send of an agent of a team a node runs
    Timeline {
        #[command(subcommand)]
        command: timeline_cli::TimelineCommand,
    },
    PlanSuggest(plan_suggest_cli::PlanSuggest),
    Export(agency_node::export::ExportArgs),
    /// Runs the node: serves the federation routes, the Client API, and the web client, and keeps replicas and the outbox moving
    Serve,
}

fn data_dir(cli: &Cli) -> DataDir {
    let root = cli
        .dir
        .clone()
        .or_else(|| std::env::var_os("AGENCY_DIR").map(PathBuf::from))
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".agency")
        });
    DataDir::new(root)
}

fn id(raw: &str) -> Result<Id> {
    Id::parse(raw).map_err(anyhow::Error::msg)
}

/// `path` made absolute against the current directory, so it means the same when the node runs from
/// another directory (a launchd service runs from `/`).
fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).with_context(|| format!("cannot make {} absolute", path.display()))
}

async fn run(cli: Cli) -> Result<()> {
    let data = data_dir(&cli);
    if let Command::Init(args) = &cli.command {
        return init_cli::run(&data, args);
    }
    if let Command::AgentKey {
        command: agent_key_cli::AgentKeyCommand::New(args),
    } = &cli.command
    {
        return agent_key_cli::new_key(args);
    }
    if let Command::AgentKey {
        command: agent_key_cli::AgentKeyCommand::SendMessage(args),
    } = &cli.command
    {
        return agent_message_cli::run(&data, args).await;
    }
    if let Command::AgentKey { command } = &cli.command {
        match command {
            agent_key_cli::AgentKeyCommand::SignVerdict(args) => {
                return agent_verdict_cli::sign(args)
            }
            agent_key_cli::AgentKeyCommand::VerifyVerdict(args) => {
                return agent_verdict_cli::verify(args)
            }
            _ => {}
        }
    }
    data.check_format()?;
    if let Command::AgentKey { command } = &cli.command {
        return agent_key_cli::run(&data, command);
    }
    if let Command::Funding { command } = &cli.command {
        let none = funding_cli::run(&data, command)?;
        std::process::exit(if none { 3 } else { 0 });
    }
    if let Command::Mcp(args) = cli.command {
        return mcp_cli::run(&data, args).await;
    }
    if let Command::Progress(args) = cli.command {
        return progress_cli::run(&data, args).await;
    }
    if let Command::Timeline { command } = cli.command {
        return timeline_cli::run(&data, command).await;
    }
    if let Command::PlanSuggest(args) = cli.command {
        return plan_suggest_cli::run(&data, args).await;
    }
    if let Command::AgentMessageRecord(args) = &cli.command {
        return agent_message_record_cli::run(&data, args);
    }
    if let Command::Logs(args) = &cli.command {
        return logs_cli::run(&data, args);
    }
    if let Command::Metrics(args) = &cli.command {
        return metrics_cli::run(&data, args);
    }
    if let Command::Diagnostics(args) = &cli.command {
        return diagnostics_cli::run(&data, args);
    }
    if let Command::Export(args) = &cli.command {
        if let Some(dir) = args.only_verifies() {
            return agency_node::export::verify_dir(dir);
        }
    }
    let cli_data = data.clone();
    let opened = agency_node::open(data, Overrides::default())?;
    let node = opened.node.clone();
    match cli.command {
        Command::Init(_)
        | Command::Funding { .. }
        | Command::Logs(_)
        | Command::AgentMessageRecord(_)
        | Command::AgentKey { .. }
        | Command::Metrics(_)
        | Command::Diagnostics(_)
        | Command::Progress(_)
        | Command::Timeline { .. }
        | Command::PlanSuggest(_)
        | Command::Mcp(_) => {
            unreachable!()
        }
        Command::Budget(args) => budget_cli::run(&node, args).await?,
        Command::OrgCreate(args) => org_cli::org_create(&node, args)?,
        Command::OrgForget(args) => org_forget_cli::org_forget(&node, args)?,
        Command::TeamAdd(args) => team_cli::team_add(&node, args).await?,
        Command::DeptAdd(args) => dept_cli::dept_add(&node, args)?,
        Command::DeptSet(args) => dept_cli::dept_set(&node, args)?,
        Command::DeptRemove(args) => dept_cli::dept_remove(&node, args)?,
        Command::OrgShape(args) => unit_cli::org_shape(&node, args).await?,
        Command::OrgApply(args) => unit_cli::org_apply(&node, args).await?,
        Command::UnitAdd(args) => unit_cli::unit_add(&node, args)?,
        Command::UnitSet(args) => unit_cli::unit_set(&node, args).await?,
        Command::TalkCustody(args) => talk_custody_cli::talk_custody(&node, args)?,
        Command::UnitBudget(args) => unit_cli::unit_budget(&node, args)?,
        Command::UnitRemove(args) => unit_cli::unit_remove(&node, args)?,
        Command::AgentAdd(args) => unit_cli::agent_add(&node, args)?,
        Command::AgentSet(args) => unit_cli::agent_set(&node, args)?,
        Command::AgentRemove(args) => unit_cli::agent_remove(&node, args)?,
        Command::OrgHead(args) => unit_cli::org_head(&node, args)?,
        Command::SequencerKeySet(args) => unit_key_cli::sequencer_key_set(&node, args)?,
        Command::UnitKeySet(args) => unit_key_cli::unit_key_set(&node, args)?,
        Command::UnitKeyRemove(args) => unit_key_cli::unit_key_remove(&node, args)?,
        Command::UnitKeySuspend(args) => unit_key_cli::unit_key_suspend(&node, args, true)?,
        Command::UnitKeyResume(args) => unit_key_cli::unit_key_suspend(&node, args, false)?,
        Command::UnitKeyCreate(args) => unit_holder_cli::unit_key_create(&node, args)?,
        Command::UnitTakeBack(args) => unit_key_cli::unit_take_back(&node, args)?,
        Command::UnitApply(args) => unit_holder_cli::unit_apply(&node, args).await?,
        Command::Directory(args) => directory_cli::run(&node, args)?,
        Command::SeatAdd(args) => seat_cli::seat_add(&node, args)?,
        Command::SeatSet(args) => seat_cli::seat_set(&node, args)?,
        Command::SeatRemove(args) => seat_cli::seat_remove(&node, args)?,
        Command::Audit(args) => audit_cli::audit(&node, args)?,
        Command::Decisions(args) => decisions_cli::decisions(&node, args)?,
        Command::MemberRemove(args) => member_cli::member_remove(&node, args)?,
        Command::DeviceReset(args) => device_reset_cli::device_reset(&node, args)?,
        Command::MemberSet(args) => member_cli::member_set(&node, args)?,
        Command::GuestRemove(args) => member_cli::guest_remove(&node, args)?,
        Command::Guests(args) => member_cli::guests(&node, args)?,
        Command::SeatMerge(args) => seat_cli::seat_merge(&node, args)?,
        Command::Claims => claim_cli::list(&node)?,
        Command::ClaimConfirm(args) => claim_cli::confirm(&node, args).await?,
        Command::ClaimReject(args) => claim_cli::reject(&node, args).await?,
        Command::SeatInvite(args) => claim_cli::seat_invite(&node, args)?,
        Command::ExternalAdd(args) => seat_cli::external_add(&node, args)?,
        Command::ExternalSet(args) => seat_cli::external_set(&node, args)?,
        Command::ExternalRemove(args) => seat_cli::external_remove(&node, args)?,
        Command::TeamDept(args) => dept_cli::team_dept(&node, args)?,
        Command::TeamPlan(args) => dept_cli::team_plan(&node, args)?,
        Command::OutcomeAdd(args) => outcome_cli::outcome_add(&node, args).await?,
        Command::OutcomeList(args) => outcome_cli::outcome_list(&node, args)?,
        Command::KpiAdd(args) => kpi_cli::kpi_add(&node, args)?,
        Command::KpiSet(args) => kpi_cli::kpi_set(&node, args)?,
        Command::NodeProof(args) => node_proof_cli::node_proof(&node, args)?,
        Command::KpiRemove(args) => kpi_cli::kpi_remove(&node, args)?,
        Command::PlanAim(args) => kpi_cli::plan_aim(&node, args)?,
        Command::PlanUnaim(args) => kpi_cli::plan_unaim(&node, args)?,
        Command::TargetSet(args) => target_cli::target_set(&node, args)?,
        Command::TargetClear(args) => target_cli::target_clear(&node, args)?,
        Command::TeamParties(args) => team_parties_cli::team_parties(&node, args)?,
        Command::TeamSet(args) => team_cli::team_set(&node, args)?,
        Command::TeamRemove(args) => team_cli::team_remove(&node, args)?,
        Command::RootSign(args) => root_sign_cli::root_sign(&node, args).await?,
        Command::RootApprovals(args) => root_approvals_cli::root_approvals(&node, args)?,
        Command::RootRecovery(args) => recovery_cli::root_recovery(&node, args).await?,
        Command::RootRecover(args) => recovery_cli::root_recover(&node, args).await?,
        Command::RootCancelRecovery(args) => recovery_cli::root_cancel_recovery(&node, args)?,
        Command::RootRotate(args) => org_cli::root_rotate(&node, args)?,
        Command::TeamMove(args) => team_cli::team_move(&node, args).await?,
        Command::Invite(args) => invite_cli::invite(&node, args)?,
        Command::Invites(args) => invite_cli::list(&node, args)?,
        Command::InviteRevoke(args) => invite_cli::revoke(&node, args).await?,
        Command::Join(args) => invite_cli::join_org(&node, args).await?,
        Command::Decide(args) => decide_cli::decide(&node, &cli_data, args).await?,
        Command::DeviceAdd(args) => device_cli::device_add(&node, &cli_data, args).await?,
        Command::Sync => status_cli::sync(&node).await?,
        Command::Status => status_cli::status(&node, &cli_data).await,
        Command::RuntimeProofKey => {
            println!("{}", agency_node::runtime_proof::key_to_pin(&node)?)
        }
        Command::TalkCheck(args) => talk_check_cli::talk_check(&node, &cli_data, args).await?,
        Command::Export(args) => agency_node::export::run(&node, args)?,
        Command::Serve => serve_cli::serve(opened).await?,
    }
    Ok(())
}

fn main() {
    // The page check of `ask_owner` runs here in a process of its own, before any runtime or command line, so that a
    // page that runs it out of stack ends only this process (agency_node::page_check).
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(page_check::CHILD_COMMAND))
    {
        std::process::exit(page_check::run_child());
    }
    run_command_line();
}

#[tokio::main]
async fn run_command_line() {
    if let Err(error) = run(Cli::parse()).await {
        eprintln!("agency: {error:#}");
        std::process::exit(1);
    }
}
