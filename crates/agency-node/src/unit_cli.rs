//! `agency org-shape`, `unit-add`, `unit-set`, `unit-budget`, `unit-remove`, `agent-add`, `agent-set`, `agent-remove` and
//! `org-head`: moving an org to units (agency#674), and the units, agents and heads of one, changed on the root
//! key's node. The department and team commands work on both shapes.
use crate::dept_cli::{cleared_or, id, optional, report};
use agency_core::reorganize::{self, Reorganization};
use agency_core::units::{self, AgentChange, UnitChange};
use agency_core::Node;
use agency_proto::org_chart::OrgChart;
use agency_proto::org_units::{Agent, OrgUnit};
use anyhow::{Context, Result};
use clap::Args;
use std::io::{IsTerminal, Write};

/// Moves an org written with departments and teams to units, as one version (on the root key's node): the move,
/// an agent for each agent the runtime of each team on this node reports, and each team's lead as its unit's
/// head. It prints what it would sign and asks first. It is refused, with the reason, when a department and a
/// team share an id or a node of the org does not list `unitShape` yet
#[derive(Args)]
pub struct OrgShape {
    #[arg(long)]
    org: String,
    /// Moves the org and nothing else: no agent and no head from the runtimes
    #[arg(long)]
    plain: bool,
    /// Signs without asking
    #[arg(long)]
    yes: bool,
}

/// Applies the changes in a JSON file to an org written in units, as one version (on the root key's node): units,
/// seats and agents to add or change, the org's head, and what to remove. One change the org refuses writes nothing
#[derive(Args)]
pub struct OrgApply {
    #[arg(long)]
    org: String,
    /// The file: {"units": [{"id", "label", "parent", "head"}], "agents": [{"id", "label", "unit"}], "seats": [{"id", "label", "unit"}], "head": "id", "remove": {"units": [], "agents": []}}
    #[arg(long)]
    file: std::path::PathBuf,
    /// Signs without asking
    #[arg(long)]
    yes: bool,
}

/// Adds a unit that no harness runs, to an org written in units (on the root key's node)
#[derive(Args)]
pub struct UnitAdd {
    #[arg(long)]
    org: String,
    /// The unit's id
    #[arg(long)]
    unit: String,
    #[arg(long)]
    label: String,
    /// The unit it is in
    #[arg(long)]
    parent: Option<String>,
    /// The person or agent who heads it (an id)
    #[arg(long)]
    head: Option<String>,
}

/// Changes a unit's label, parent, or head, or makes it a team run on a node (on the root key's node)
#[derive(Args)]
pub struct UnitSet {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
    #[arg(long)]
    label: Option<String>,
    /// The unit it is in
    #[arg(long, conflicts_with = "no_parent")]
    parent: Option<String>,
    /// Puts it at the top, in no unit
    #[arg(long)]
    no_parent: bool,
    /// The person or agent who heads it (an id)
    #[arg(long, conflicts_with = "no_head")]
    head: Option<String>,
    /// Leaves it without a head
    #[arg(long)]
    no_head: bool,
    /// Makes it a team, run by the harness of the node at this origin (http(s)://host[:port])
    #[arg(long, conflicts_with = "no_node")]
    node: Option<String>,
    /// Makes it no team: no node runs it
    #[arg(long)]
    no_node: bool,
}

/// Sets the weekly budget of one or several units, in whole US dollars at API prices, in one version with one
/// signature (on the root key's node): `--unit <unit>=<usd>` for each, and `--clear <unit>` takes one away. All of
/// them or none: a unit that does not exist, one named twice, or one that has a plan (its budget is its plan's)
/// refuses all. What a unit gives to the units below it may pass its own: that is told by the budget route, never
/// refused
#[derive(Args)]
pub struct UnitBudgetArgs {
    #[arg(long)]
    org: String,
    /// The budget of one unit, `<unit>=<whole US dollars>` (at most 1000000), once for each unit
    #[arg(
        long = "unit",
        value_name = "UNIT=USD",
        required_unless_present = "clear"
    )]
    unit: Vec<String>,
    /// A unit whose budget is taken away, once for each unit
    #[arg(long, value_name = "UNIT")]
    clear: Vec<String>,
}

/// One `--unit` of `agency unit-budget`: `<unit>=<usd>`.
fn parse_budget(raw: &str) -> Result<(agency_proto::Id, Option<u32>)> {
    let (unit, usd) = raw
        .split_once('=')
        .with_context(|| format!("`{raw}` is not <unit>=<whole US dollars>"))?;
    let usd: u32 = usd
        .parse()
        .with_context(|| format!("`{usd}` is not a whole number of US dollars"))?;
    Ok((id(unit)?, Some(usd)))
}

pub fn unit_budget(node: &Node, args: UnitBudgetArgs) -> Result<()> {
    let mut budgets: Vec<(agency_proto::Id, Option<u32>)> = vec![];
    for raw in &args.unit {
        budgets.push(parse_budget(raw)?);
    }
    for unit in &args.clear {
        budgets.push((id(unit)?, None));
    }
    let count = budgets.len();
    let (doc, set) = units::set_budgets(node, &id(&args.org)?, budgets)?;
    let names = |units: &[agency_proto::Id]| {
        units
            .iter()
            .map(agency_proto::Id::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut what = format!(
        "Set the weekly budgets of {} of {count} units of org {}: {}",
        set.changed.len(),
        args.org,
        names(&set.changed)
    );
    if !set.unchanged.is_empty() {
        what.push_str(&format!("; already as asked: {}", names(&set.unchanged)));
    }
    report(what, &doc);
    Ok(())
}

/// Removes a unit that holds no unit, member, seat, agent, or team (on the root key's node)
#[derive(Args)]
pub struct UnitRemove {
    #[arg(long)]
    org: String,
    #[arg(long)]
    unit: String,
}

/// Adds an agent of the org: it has no key, no account and no devices (on the root key's node)
#[derive(Args)]
pub struct AgentAdd {
    #[arg(long)]
    org: String,
    /// The agent's id
    #[arg(long)]
    agent: String,
    #[arg(long)]
    label: String,
    /// The unit it is in
    #[arg(long)]
    unit: Option<String>,
}

/// Changes an agent's label or unit (on the root key's node)
#[derive(Args)]
pub struct AgentSet {
    #[arg(long)]
    org: String,
    #[arg(long)]
    agent: String,
    #[arg(long)]
    label: Option<String>,
    /// The unit it is in
    #[arg(long, conflicts_with = "no_unit")]
    unit: Option<String>,
    /// Takes it out of its unit
    #[arg(long)]
    no_unit: bool,
}

/// Removes an agent that heads no unit and not the org (on the root key's node)
#[derive(Args)]
pub struct AgentRemove {
    #[arg(long)]
    org: String,
    #[arg(long)]
    agent: String,
}

/// Names the org's head, or with --none leaves it to the root's person (on the root key's node)
#[derive(Args)]
pub struct OrgHead {
    #[arg(long)]
    org: String,
    #[arg(long, required_unless_present = "none", conflicts_with = "none")]
    head: Option<String>,
    #[arg(long)]
    none: bool,
}

/// Asks whether to sign, unless `yes`. A node's owner signs with a presence check, so what is signed is shown first;
/// without a terminal to ask on, `--yes` is the way.
pub(crate) fn confirm(yes: bool) -> Result<()> {
    if yes {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        anyhow::bail!(
            "nothing was signed: there is no terminal to ask on; run again with --yes to sign it"
        );
    }
    print!("Sign this version? [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim(), "y" | "Y" | "yes") {
        anyhow::bail!("nothing was signed");
    }
    Ok(())
}

pub async fn org_shape(node: &Node, args: OrgShape) -> Result<()> {
    let org = id(&args.org)?;
    let plan = if args.plain {
        reorganize::MovePlan {
            change: Reorganization::default(),
            people: vec![],
            lines: vec![format!(
                "Org {org} moves to units with no agent and no head."
            )],
        }
    } else {
        reorganize::plan_move(node, &org).await?
    };
    for line in &plan.lines {
        println!("{line}");
    }
    confirm(args.yes)?;
    let doc = reorganize::move_and_name_agents(node, &org, &plan)?;
    report(format!("Org {} is written in units now", args.org), &doc);
    if !plan.people.is_empty() {
        println!("The people of the teams are named in config.json: restart the node so that it counts them.");
    }
    Ok(())
}

/// The most a file of changes may hold: it is read whole, and an org has at most 200 units and 500 agents.
const MAX_FILE_BYTES: u64 = 1 << 20;

/// The list of changes in `file` (`org-apply`, `unit-apply`), at most 1 MiB.
pub(crate) fn read_changes(file: &std::path::Path) -> Result<Reorganization> {
    let size = std::fs::metadata(file)
        .with_context(|| format!("cannot read {}", file.display()))?
        .len();
    anyhow::ensure!(
        size <= MAX_FILE_BYTES,
        "{} is larger than 1 MiB",
        file.display()
    );
    let text =
        std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    serde_json::from_str(&text)
        .with_context(|| format!("{} is not a list of changes", file.display()))
}

pub async fn org_apply(node: &Node, args: OrgApply) -> Result<()> {
    let change = read_changes(&args.file)?;
    let org = id(&args.org)?;
    for origin in change
        .units
        .iter()
        .filter_map(|unit| unit.node.clone().flatten())
    {
        read_new_node(node, &org, &origin).await?;
    }
    let current = node.store().load_org(&org)?;
    for line in agency_core::change_plan::describe(&change, current.as_ref().map(|doc| &doc.body)) {
        println!("{line}");
    }
    confirm(args.yes)?;
    let doc = reorganize::reorganize(node, &org, &change)?;
    report(format!("Changed org {} in one version", args.org), &doc);
    Ok(())
}

pub fn unit_add(node: &Node, args: UnitAdd) -> Result<()> {
    let unit = OrgUnit::new(id(&args.unit)?, args.label)
        .with_parent(optional(args.parent.as_deref())?)
        .with_head(optional(args.head.as_deref())?);
    let doc = units::add(node, &id(&args.org)?, unit)?;
    report(
        format!("Added unit {} to org {}", args.unit, args.org),
        &doc,
    );
    Ok(())
}

pub async fn unit_set(node: &Node, args: UnitSet) -> Result<()> {
    let (org, unit) = (id(&args.org)?, id(&args.unit)?);
    if let Some(origin) = &args.node {
        read_new_node(node, &org, origin).await?;
    }
    let team = match (args.no_node, args.node) {
        (true, _) => Some(None),
        (false, origin) => origin.map(Some),
    };
    let is_placed_here = team
        .as_ref()
        .is_some_and(|at| at.as_deref() == Some(&*node.url()));
    let change = UnitChange {
        label: args.label,
        parent: cleared_or(args.no_parent, args.parent.as_deref())?,
        head: cleared_or(args.no_head, args.head.as_deref())?,
        team,
    };
    let doc = units::change(node, &org, &unit, change)?;
    report(
        format!("Changed unit {} of org {}", args.unit, args.org),
        &doc,
    );
    if is_placed_here && node.hosted(&org, &unit).is_none() {
        let unserved = node.served_teams().unserved;
        let why = unserved
            .iter()
            .find(|one| one.org == org && one.team == unit);
        match why {
            Some(why) => println!("{}", why.line()),
            None => println!("No harness runs it here yet."),
        }
    }
    Ok(())
}

/// Reads the node at `origin` before a version names it, as `team-add` does: the root checks what each node of the
/// org speaks before it signs, and a node it never read is one it knows nothing of. A malformed origin is refused
/// here, before anything is read.
async fn read_new_node(node: &Node, org: &agency_proto::Id, origin: &str) -> Result<()> {
    anyhow::ensure!(
        agency_proto::org::is_node_origin(origin),
        "a team's node must be http(s)://host[:port], not {origin}"
    );
    if origin != node.url() {
        agency_core::peer_about::read_origin(node, org, origin).await?;
    }
    Ok(())
}

pub fn unit_remove(node: &Node, args: UnitRemove) -> Result<()> {
    let doc = units::remove(node, &id(&args.org)?, &id(&args.unit)?)?;
    report(
        format!("Removed unit {} from org {}", args.unit, args.org),
        &doc,
    );
    Ok(())
}

pub fn agent_add(node: &Node, args: AgentAdd) -> Result<()> {
    let agent = Agent::new(
        id(&args.agent)?,
        args.label,
        optional(args.unit.as_deref())?,
    );
    let doc = units::add_agent(node, &id(&args.org)?, agent)?;
    report(
        format!("Added agent {} to org {}", args.agent, args.org),
        &doc,
    );
    Ok(())
}

pub fn agent_set(node: &Node, args: AgentSet) -> Result<()> {
    let change = AgentChange {
        label: args.label,
        unit: cleared_or(args.no_unit, args.unit.as_deref())?,
    };
    let doc = units::change_agent(node, &id(&args.org)?, &id(&args.agent)?, change)?;
    report(
        format!("Changed agent {} of org {}", args.agent, args.org),
        &doc,
    );
    Ok(())
}

pub fn agent_remove(node: &Node, args: AgentRemove) -> Result<()> {
    let doc = units::remove_agent(node, &id(&args.org)?, &id(&args.agent)?)?;
    report(
        format!("Removed agent {} from org {}", args.agent, args.org),
        &doc,
    );
    Ok(())
}

pub fn org_head(node: &Node, args: OrgHead) -> Result<()> {
    let head = optional(args.head.as_deref())?;
    let doc = units::set_head(node, &id(&args.org)?, head)?;
    let now = args
        .head
        .as_deref()
        .map_or("the root's person".to_owned(), str::to_owned);
    report(format!("The head of org {} is {now}", args.org), &doc);
    Ok(())
}

/// The lines `agency status` shows where a team's runtime names another lead than the unit's head (or the unit
/// names no head while its runtime names a lead). The definition wins and is never changed by the node: the owner
/// fixes the difference with `unit-set --head`.
pub fn lead_lines(chart: &OrgChart) -> Vec<String> {
    chart
        .units
        .iter()
        .filter_map(|unit| {
            let lead = unit.runtime_lead.as_ref()?;
            let named = match &lead.party {
                Some(party) => format!("{} ({party})", agency_proto::org::printable(&lead.name)),
                None => agency_proto::org::printable(&lead.name),
            };
            let head = unit.head.as_ref().map_or_else(
                || "the org names no head".to_owned(),
                |head| format!("the org names {head} as head"),
            );
            Some(format!(
                "  Team {}: its runtime's lead is {named}; {head} (agency unit-set --org {} --unit {} --head <id>)",
                unit.id, chart.org, unit.id
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(head: &str, lead: &str) -> OrgChart {
        serde_json::from_value(serde_json::json!({
            "org": "acme", "label": "Acme", "version": 2, "shape": 2,
            "units": [{
                "id": "app", "label": "App", "team": { "node": "https://n.example" },
                "holds": { "people": 0, "agents": 0 },
                "runtimeLead": { "name": lead, "party": "app-lead" }
            }],
            "members": []
        }))
        .map(|mut chart: OrgChart| {
            chart.units[0].head = (!head.is_empty()).then(|| Id::parse(head).unwrap());
            chart
        })
        .unwrap()
    }

    use agency_proto::Id;

    #[test]
    fn a_unit_budget_is_a_unit_and_whole_dollars() {
        let (unit, usd) = parse_budget("web=300").unwrap();
        assert_eq!((unit.as_str(), usd), ("web", Some(300)));
        for bad in [
            "web",
            "web=",
            "web=1.5",
            "web=-1",
            "web=abc",
            "=5",
            "web=5000000000",
        ] {
            assert!(parse_budget(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_runtimes_lead_that_the_org_does_not_name_is_said_with_how_to_fix_it() {
        let lines = lead_lines(&chart("", "lead"));
        assert_eq!(
            lines,
            ["  Team app: its runtime's lead is lead (app-lead); the org names no head (agency unit-set --org acme --unit app --head <id>)"]
        );
        let lines = lead_lines(&chart("dan", "lead"));
        assert!(lines[0].contains("the org names dan as head"), "{lines:?}");
    }

    #[test]
    fn a_unit_whose_runtime_names_no_other_lead_says_nothing() {
        let mut agreed = chart("app-lead", "lead");
        agreed.units[0].runtime_lead = None;
        assert!(lead_lines(&agreed).is_empty());
    }

    #[test]
    fn the_name_of_a_lead_is_made_printable() {
        let lines = lead_lines(&chart("", "pla\u{202e}nner"));
        assert!(lines[0].contains("pla?nner"), "{lines:?}");
    }
}
