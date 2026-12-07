//! `agency unit-key-set --agent`, on the root key's node (agency#2024): delegates a unit to an agent of it, which signs
//! the changes below the unit with a key it holds where it runs. What the delegation hands over is what its reach and
//! limits say: with no reach named it is the whole unit (the units below it and its agents), and nothing else is
//! imposed beyond what only the root signs.
use crate::dept_cli::{id, report};
use agency_core::unit_delegations::{set_agent_delegation, whole_unit};
use agency_core::Node;
use agency_proto::agent_unit_keys::{AgentDelegation, MAX_PER_DAY, MAX_PER_HOUR};
use agency_proto::{Id, PublicKey};
use anyhow::{anyhow, Result};
use clap::Args;

/// The versions an hour and a day a delegation allows when the delegator names none.
const DEFAULT_PER_HOUR: u32 = 6;
const DEFAULT_PER_DAY: u32 = 50;

/// What `unit-key-set --agent` may name besides the key; each is refused without `--agent`.
#[derive(Args, Default)]
pub struct AgentDelegationArgs {
    /// The units below the unit the agent may change (default with no reach named: every unit below it)
    #[arg(long, value_delimiter = ',')]
    reach_units: Vec<String>,
    /// The agents the agent may change (default with no reach named: every agent in the unit and below, itself included)
    #[arg(long, value_delimiter = ',')]
    reach_agents: Vec<String>,
    /// The external parties the agent may change (default: none)
    #[arg(long, value_delimiter = ',')]
    reach_externals: Vec<String>,
    /// When the delegation ends (RFC 3339); without it the delegation lasts until it is taken back, suspended or removed
    #[arg(long)]
    until: Option<String>,
    /// The unit whose delegation this one is handed on from (the nearest above it)
    #[arg(long)]
    under: Option<String>,
    /// The most, in whole US dollars a week, that the budget of the unit and below may be raised to (default 0: no raise)
    #[arg(long)]
    budget_ceiling_usd: Option<u32>,
    /// The most versions the key may sign in an hour (1 to 30, default 6)
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_PER_HOUR)))]
    per_hour: Option<u32>,
    /// The most versions the key may sign in a day (1 to 200, default 50)
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_PER_DAY)))]
    per_day: Option<u32>,
    /// The most removals one version may make (default 0: none)
    #[arg(long)]
    removals_per_version: Option<u32>,
    /// The most removals the key may make in an hour (default 0: none)
    #[arg(long)]
    removals_per_hour: Option<u32>,
}

impl AgentDelegationArgs {
    /// Whether any of them is given.
    pub fn is_given(&self) -> bool {
        !(self.reach_units.is_empty()
            && self.reach_agents.is_empty()
            && self.reach_externals.is_empty()
            && self.until.is_none()
            && self.under.is_none()
            && self.budget_ceiling_usd.is_none()
            && self.per_hour.is_none()
            && self.per_day.is_none()
            && self.removals_per_version.is_none()
            && self.removals_per_hour.is_none())
    }

    fn per_hour(&self) -> u32 {
        self.per_hour.unwrap_or(DEFAULT_PER_HOUR)
    }

    fn per_day(&self) -> u32 {
        self.per_day.unwrap_or(DEFAULT_PER_DAY)
    }
}

fn ids(raw: &[String]) -> Result<Vec<Id>> {
    raw.iter().map(|one| id(one)).collect()
}

/// The delegation `unit-key-set --agent` names: `agent` holds `public_key` for `unit`. `whole` is what the unit holds, asked
/// for only when no reach is named.
fn delegation_from(
    unit: &Id,
    agent: &Id,
    public_key: PublicKey,
    args: &AgentDelegationArgs,
    whole: impl FnOnce() -> Result<(Vec<Id>, Vec<Id>)>,
) -> Result<AgentDelegation> {
    let (mut units, mut agents, externals) = (
        ids(&args.reach_units)?,
        ids(&args.reach_agents)?,
        ids(&args.reach_externals)?,
    );
    if units.is_empty() && agents.is_empty() && externals.is_empty() {
        (units, agents) = whole()?;
    }
    Ok(
        AgentDelegation::new(unit.clone(), agent.clone(), public_key)
            .with_until(args.until.clone())
            .with_under(args.under.as_deref().map(id).transpose()?)
            .with_reach(units, agents, externals)
            .with_ceiling(args.budget_ceiling_usd.unwrap_or_default())
            .with_limits(
                args.per_hour(),
                args.per_day(),
                args.removals_per_version.unwrap_or_default(),
                args.removals_per_hour.unwrap_or_default(),
            ),
    )
}

/// Signs a version that delegates `unit` to `agent`, and says what it hands over.
pub fn unit_key_set_agent(
    node: &Node,
    org: &Id,
    unit: &Id,
    agent: &Id,
    public_key: PublicKey,
    args: &AgentDelegationArgs,
) -> Result<()> {
    let delegation = delegation_from(unit, agent, public_key, args, || {
        let current = node
            .store()
            .load_org(org)?
            .ok_or_else(|| anyhow!("this node does not hold org {org}"))?;
        Ok(whole_unit(&current.body, unit))
    })?;
    let (units, agents, externals) = (
        delegation.units.len(),
        delegation.agents.len(),
        delegation.externals.len(),
    );
    let doc = set_agent_delegation(node, org, delegation)?;
    report(
        format!(
            "{agent} now signs the changes below unit {unit} of org {org} with its own key, within a reach of {units} units, {agents} agents and {externals} external parties, {} versions an hour and {} a day, {}",
            args.per_hour(),
            args.per_day(),
            args.until
                .as_deref()
                .map_or_else(|| "with no end".to_owned(), |until| format!("until {until}")),
        ),
        &doc,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_key_cli::UnitKeySet;
    use clap::Parser;

    #[derive(Parser)]
    struct Wrapper {
        #[command(flatten)]
        set: UnitKeySet,
    }

    fn parse(extra: &[&str]) -> Result<UnitKeySet, clap::Error> {
        let base = ["x", "--org", "acme", "--unit", "dev", "--public-key", "k"];
        Wrapper::try_parse_from(base.iter().chain(extra)).map(|wrapper| wrapper.set)
    }

    fn key() -> PublicKey {
        agency_proto::AccountKey::from_seed([3; 32]).public()
    }

    fn build(extra: &[&str]) -> AgentDelegation {
        let set = parse(extra).unwrap();
        let whole = || Ok((vec![id("qa")?], vec![id("scout")?]));
        delegation_from(
            &id("dev").unwrap(),
            &id("scout").unwrap(),
            key(),
            &set.agent_options,
            whole,
        )
        .unwrap()
    }

    #[test]
    fn a_member_needs_its_account_and_counts_and_an_agent_none_of_them() {
        assert!(parse(&[]).is_err());
        assert!(parse(&["--account", "bob", "--units", "1"]).is_err());
        assert!(parse(&["--account", "bob", "--units", "1", "--agents", "1"]).is_ok());
        assert!(parse(&["--agent", "scout"]).is_ok());
        for conflicting in [["--account", "bob"], ["--units", "1"], ["--agents", "1"]] {
            let named = ["--agent", "scout"]
                .into_iter()
                .chain(conflicting)
                .collect::<Vec<_>>();
            assert!(parse(&named).is_err(), "{conflicting:?}");
        }
    }

    #[test]
    fn what_an_agent_delegation_sets_is_given_only_when_named() {
        assert!(!parse(&["--agent", "scout"])
            .unwrap()
            .agent_options
            .is_given());
        for option in [
            ["--reach-units", "qa"],
            ["--reach-agents", "scout"],
            ["--reach-externals", "legal"],
            ["--until", "2027-01-01T00:00:00Z"],
            ["--under", "top"],
            ["--budget-ceiling-usd", "10"],
            ["--per-hour", "2"],
            ["--per-day", "9"],
            ["--removals-per-version", "1"],
            ["--removals-per-hour", "1"],
        ] {
            let named = ["--agent", "scout"]
                .into_iter()
                .chain(option)
                .collect::<Vec<_>>();
            assert!(
                parse(&named).unwrap().agent_options.is_given(),
                "{option:?}"
            );
        }
    }

    #[test]
    fn with_no_reach_named_the_agent_gets_the_whole_unit_and_the_tightest_useful_limits() {
        let delegation = build(&["--agent", "scout"]);
        assert_eq!(ids_of(&delegation.units), ["qa"]);
        assert_eq!(ids_of(&delegation.agents), ["scout"]);
        assert!(
            delegation.externals.is_empty()
                && delegation.until.is_none()
                && delegation.under.is_none()
        );
        assert_eq!(
            (
                delegation.per_hour,
                delegation.per_day,
                delegation.removals_per_version,
                delegation.removals_per_hour,
                delegation.weekly_budget_ceiling_usd
            ),
            (6, 50, 0, 0, 0)
        );
    }

    #[test]
    fn a_reach_that_is_named_is_exactly_what_is_handed_over_and_the_rest_is_set_as_asked() {
        let delegation = build(&[
            "--agent",
            "scout",
            "--reach-agents",
            "scout,tester",
            "--reach-externals",
            "legal",
            "--until",
            "2027-01-01T00:00:00Z",
            "--under",
            "top",
            "--budget-ceiling-usd",
            "100",
            "--per-hour",
            "2",
            "--per-day",
            "9",
            "--removals-per-version",
            "3",
            "--removals-per-hour",
            "4",
        ]);
        assert!(
            delegation.units.is_empty(),
            "naming a reach does not add the whole unit"
        );
        assert_eq!(ids_of(&delegation.agents), ["scout", "tester"]);
        assert_eq!(ids_of(&delegation.externals), ["legal"]);
        assert_eq!(delegation.until.as_deref(), Some("2027-01-01T00:00:00Z"));
        assert_eq!(
            delegation
                .under
                .as_ref()
                .map(ToString::to_string)
                .as_deref(),
            Some("top")
        );
        assert_eq!(
            (
                delegation.per_hour,
                delegation.per_day,
                delegation.removals_per_version,
                delegation.removals_per_hour,
                delegation.weekly_budget_ceiling_usd
            ),
            (2, 9, 3, 4, 100)
        );
    }

    #[test]
    fn naming_any_one_kind_of_reach_is_naming_a_reach() {
        for (flag, value) in [
            ("--reach-units", "qa"),
            ("--reach-agents", "scout"),
            ("--reach-externals", "legal"),
        ] {
            let delegation = build(&["--agent", "scout", flag, value]);
            let named = [flag];
            assert_eq!(
                (
                    named
                        .contains(&"--reach-units")
                        .then(|| ids_of(&delegation.units)),
                    named
                        .contains(&"--reach-agents")
                        .then(|| ids_of(&delegation.agents)),
                    named
                        .contains(&"--reach-externals")
                        .then(|| ids_of(&delegation.externals)),
                ),
                (
                    (flag == "--reach-units").then(|| vec![value.to_owned()]),
                    (flag == "--reach-agents").then(|| vec![value.to_owned()]),
                    (flag == "--reach-externals").then(|| vec![value.to_owned()]),
                )
            );
            let others = [&delegation.units, &delegation.agents, &delegation.externals]
                .iter()
                .map(|list| list.len())
                .sum::<usize>();
            assert_eq!(
                others, 1,
                "{flag}: the whole unit is not added to a reach that is named"
            );
        }
    }

    #[test]
    fn the_limits_are_within_what_a_delegation_may_hold() {
        assert!(parse(&["--agent", "scout", "--per-hour", "0"]).is_err());
        assert!(parse(&["--agent", "scout", "--per-hour", "31"]).is_err());
        assert!(parse(&["--agent", "scout", "--per-hour", "30", "--per-day", "200"]).is_ok());
        assert!(parse(&["--agent", "scout", "--per-day", "201"]).is_err());
    }

    fn ids_of(list: &[Id]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }
}
