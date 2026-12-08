//! A broken rule's `request` ("`request`" of "When a rule breaks" in docs/protocol.md; agency#3449): after a read, the
//! requests that are due are filed in their team's runtime from the reserved name `rules`, and those whose breaking ended
//! are closed. Each request is claimed under the node's write lock (its attempt written), asked without the lock, and
//! settled under the lock again, so a runtime that takes 20 seconds holds up no read of another rule. What is decided
//! at each step is a pure step of `breakings`; this module makes the calls and writes the log lines.
use super::breakings::{
    due, is_past_resend, kept_call, outcome_of, Action, CallMade, Outcome, RequestCall,
    RequestWords, RuleBreakings, RuleOf, Said, Step, BOUNDS,
};
use crate::config::HostedTeam;
use crate::error::Result;
use crate::node::Node;
use crate::ports::NodeWriteError;
use agency_proto::agent_tools::{AgentClose, Ask, AskKind, Asked};
use agency_proto::org::printable;
use agency_proto::runtime::{Describe, WriteId};
use agency_proto::Id;
use std::collections::BTreeSet;

/// The reserved name the node's requests are filed from.
pub const FROM: &str = "rules";
/// The note of the node's close of a request whose breaking ended.
pub const CLOSE_NOTE: &str = "The rule is kept again.";
/// How long a label in a request's words may be, in characters.
const LABEL_MAX: usize = 80;

/// After a read: the requests that no longer wait are let go, the due ones filed, and those whose breaking ended closed.
/// A record that cannot be read takes no action (`agency status` says so).
pub(super) async fn act(node: &Node) -> Result<()> {
    let Ok(snapshot) = node.store().rule_breakings() else {
        return Ok(());
    };
    let read_at = node.now();
    let waiting = waiting(node, &snapshot).await;
    let rules = {
        let _guard = node.write_lock().lock().await;
        let Ok(record) = node.store().rule_breakings() else {
            return Ok(());
        };
        let kept = record
            .clone()
            .let_go(|one| one.filed_at_before(read_at) && !waiting.waits(&one.id));
        save_changed(node, &record, &kept)?;
        let due = due(&kept, node.now(), |one| waiting.waits(&one.id), BOUNDS);
        due.into_iter()
            .filter(|one| one.action == Action::Request)
            .map(|one| one.rule)
            .collect::<Vec<_>>()
    };
    for rule in rules {
        request(node, &rule).await?;
    }
    close_ended(node).await
}

/// The ids of the node's requests that still wait for the owner, by the views of their teams. A team whose view cannot be
/// read, or that this node no longer runs, has its requests counted as waiting: a bound never takes an unknown for room.
struct Waiting {
    unknown: BTreeSet<String>,
    listed: BTreeSet<String>,
}

impl Waiting {
    fn waits(&self, id: &str) -> bool {
        self.listed.contains(id) || self.unknown.contains(id)
    }
}

async fn waiting(node: &Node, record: &RuleBreakings) -> Waiting {
    let mut found = Waiting {
        unknown: BTreeSet::new(),
        listed: BTreeSet::new(),
    };
    let teams: BTreeSet<(Id, Id)> = record
        .requests
        .iter()
        .map(|one| (one.rule.org.clone(), one.rule.unit.clone()))
        .collect();
    for (org, unit) in teams {
        let ids = record
            .requests
            .iter()
            .filter(|one| one.rule.org == org && one.rule.unit == unit)
            .map(|one| one.id.clone());
        let view = match node.hosted(&org, &unit) {
            Some(team) => node.runtime().view(&team).await.ok(),
            None => None,
        };
        match view {
            Some(view) => found
                .listed
                .extend(view.requests.into_iter().map(|one| one.id)),
            None => found.unknown.extend(ids),
        }
    }
    found
}

/// Files the due request of `rule`, or makes its failed call again: checked, claimed, asked and settled.
async fn request(node: &Node, rule: &RuleOf) -> Result<()> {
    let checked = match checked(node, rule).await {
        Checked::Ready(ready) => ready,
        Checked::Later => return Ok(()),
        Checked::NamesRules => {
            log_word(node, rule, "waits: the team has a participant named rules");
            return Ok(());
        }
        Checked::Never(said) => return given_up(node, rule, said).await,
    };
    let Some(call) = claim(node, rule, &checked).await? else {
        return Ok(());
    };
    let write_id = call.write_id.as_deref().and_then(WriteId::parse);
    let ask = Ask {
        to: Some(checked.to.clone()),
        kind: AskKind::Question,
        title: call.words.title.clone(),
        context: call.words.context.clone(),
        document: None,
        options: Vec::new(),
        issue: None,
        blocks: Vec::new(),
        explanation: None,
    };
    let result = node
        .runtime()
        .node_ask(&checked.team, FROM, ask, write_id)
        .await;
    settle(node, rule, result, call.made).await
}

/// What the checks before a call found: the team, the runtime name of the node's account in it, and whether the
/// runtime, as described right before the call, lists `writeId`.
struct Ready {
    team: HostedTeam,
    to: String,
    lists_write_id: bool,
}

enum Checked {
    Ready(Box<Ready>),
    /// Not now: the runtime could not be described. The breaking waits for the next read.
    Later,
    /// Not now: the team's view has a participant named `rules`, whose requests would read as the node's. The breaking
    /// waits, and is logged.
    NamesRules,
    /// Not in this breaking: the team no longer passes the checks.
    Never(Said),
}

/// The checks of the protocol before each call: the unit is a team on this node, its runtime lists `ask` and `close`,
/// the node's account has a runtime name in it, the definition gives nobody the id `rules`, and the team's view names
/// no participant `rules`. The runtime is described afresh right before the call, so that the call is made only to a
/// runtime that lists what it is sent.
async fn checked(node: &Node, rule: &RuleOf) -> Checked {
    let Some(team) = node.hosted(&rule.org, &rule.unit) else {
        return Checked::Never(Said::Lost);
    };
    let Some(to) = name_of_account(node, &team) else {
        return Checked::Never(Said::Refused(400));
    };
    if names_rules(node, &rule.org) {
        return Checked::Never(Said::Refused(400));
    }
    let Ok(described) = node.runtime().described_now(&team).await else {
        return Checked::Later;
    };
    if !lists_ops(&described) {
        return Checked::Never(Said::Refused(404));
    }
    match node.runtime().view(&team).await {
        Ok(view) if view.people.iter().any(|one| one.id == FROM) => return Checked::NamesRules,
        Ok(_) => {}
        Err(_) => return Checked::Later,
    }
    Checked::Ready(Box::new(Ready {
        lists_write_id: described.takes_write_id(),
        team,
        to,
    }))
}

fn lists_ops(described: &Describe) -> bool {
    described.supports(agency_proto::agent_tools::ASK_OP)
        && described.supports(agency_proto::agent_tools::CLOSE_OP)
}

/// The runtime name of the node's account in the team: `owner` for the team's owner, or its key in the team's `people`.
fn name_of_account(node: &Node, team: &HostedTeam) -> Option<String> {
    let account = node.account();
    if team.owner == account {
        return Some("owner".to_owned());
    }
    team.people
        .iter()
        .find(|(_, id)| **id == account)
        .map(|(name, _)| name.clone())
}

/// Whether the org's definition gives a member the id `rules`; a definition that cannot be read is taken to, so that
/// nothing is filed under a name someone may hold.
fn names_rules(node: &Node, org: &Id) -> bool {
    let Ok(rules) = Id::parse(FROM) else {
        return true;
    };
    match node.store().load_org_shared(org) {
        Ok(Some(current)) => current.body.member(&rules).is_some(),
        Ok(None) | Err(_) => true,
    }
}

fn request_step<'a>(record: &'a RuleBreakings, rule: &RuleOf) -> Option<&'a Step> {
    record
        .breaking(rule)
        .and_then(|one| one.step(Action::Request))
}

/// The call a claim makes, and what it is.
struct Claimed {
    write_id: Option<String>,
    words: RequestWords,
    made: CallMade,
}

/// Under the lock: a request still due is claimed, with the key and words of its first call when it has made one, and
/// new ones otherwise. A key sent again past its bound, or to a runtime that no longer lists `writeId`, is not sent: the
/// claim counts as taken (lost). `None` when nothing is to be called.
async fn claim(node: &Node, rule: &RuleOf, ready: &Ready) -> Result<Option<Claimed>> {
    let _guard = node.write_lock().lock().await;
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(None);
    };
    let now = node.now();
    let Some(step) = request_step(&record, rule)
        .filter(|step| is_due(step, now))
        .cloned()
    else {
        return Ok(None);
    };
    let kept = kept_call(&step);
    let is_lost = match &kept {
        Some(call) => {
            call.write_id.is_some() && (is_past_resend(&step, now) || !ready.lists_write_id)
        }
        None => false,
    };
    if is_lost {
        let next = record
            .clone()
            .settled(rule, Action::Request, Outcome::Ended, now);
        save_changed(node, &record, &next)?;
        log(node, rule, Said::Lost);
        return Ok(None);
    }
    let is_resend = kept.is_some();
    let call = match kept {
        Some(call) => call,
        None => RequestCall {
            write_id: ready
                .lists_write_id
                .then(|| WriteId::from_bytes(node.random()).as_str().to_owned()),
            words: words(node, rule),
        },
    };
    let next = record
        .clone()
        .claimed(rule, Action::Request, Some(call.clone()), now);
    save_changed(node, &record, &next)?;
    let made = CallMade {
        has_key: call.write_id.is_some(),
        is_resend,
    };
    Ok(Some(Claimed {
        write_id: call.write_id,
        words: call.words,
        made,
    }))
}

/// Whether a request's step is to be called now: waiting, or claimed with its wait over (a claim without one is a call
/// in flight).
fn is_due(step: &Step, now: agency_proto::clock::OffsetDateTime) -> bool {
    match step {
        Step::Waiting => true,
        Step::Claimed {
            retry_at: Some(at), ..
        } => agency_proto::clock::parse(at.as_str()).is_some_and(|at| at <= now),
        Step::Claimed { retry_at: None, .. } | Step::Done => false,
    }
}

async fn settle(
    node: &Node,
    rule: &RuleOf,
    result: std::result::Result<Asked, NodeWriteError>,
    made: CallMade,
) -> Result<()> {
    let (outcome, said) = outcome_of(result, made);
    let _guard = node.write_lock().lock().await;
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(());
    };
    let next = record
        .clone()
        .settled(rule, Action::Request, outcome, node.now());
    save_changed(node, &record, &next)?;
    log(node, rule, said);
    Ok(())
}

/// A request that cannot be filed in this breaking: given up if waiting, ended if claimed, and logged.
async fn given_up(node: &Node, rule: &RuleOf, said: Said) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(());
    };
    let next = match request_step(&record, rule) {
        Some(Step::Claimed { .. }) => {
            record
                .clone()
                .settled(rule, Action::Request, Outcome::Ended, node.now())
        }
        _ => record.clone().given_up(rule, Action::Request),
    };
    save_changed(node, &record, &next)?;
    log(node, rule, said);
    Ok(())
}

/// The node's words for a request (see "The words"): the unit's label from the definition and the plugin's from its
/// entry (the node's own for a plugin built in, `words_of`), made printable and cut; never a word a plugin gave.
fn words(node: &Node, rule: &RuleOf) -> RequestWords {
    let unit = match node.store().load_org_shared(&rule.org) {
        Ok(Some(current)) => current
            .body
            .units()
            .find(|one| one.id == rule.unit)
            .map(|one| one.label.clone()),
        Ok(None) | Err(_) => None,
    }
    .unwrap_or_else(|| rule.unit.to_string());
    let plugin = node
        .config()
        .plugin(&rule.plugin)
        .map(|entry| super::words_of(node, entry).0)
        .unwrap_or_else(|| rule.plugin.to_string());
    let (unit, plugin) = (cut(&unit), cut(&plugin));
    let since = node
        .store()
        .rule_breakings()
        .ok()
        .and_then(|record| {
            record
                .breaking(rule)
                .map(|one| one.started.as_str().to_owned())
        })
        .unwrap_or_default();
    RequestWords {
        title: format!("A rule of \"{plugin}\" is broken in {unit}"),
        context: format!(
            "A rule of the plugin \"{plugin}\" is broken in {unit} since {since}. Which rule, and its figures, are on the unit's plugin panel on the owner's node."
        ),
    }
}

/// A label made printable and cut at `LABEL_MAX` characters, ending with `…` when it was longer.
fn cut(label: &str) -> String {
    let printable = printable(label);
    match printable.chars().count() > LABEL_MAX {
        true => printable.chars().take(LABEL_MAX - 1).chain(['…']).collect(),
        false => printable,
    }
}

/// Closes the node's requests whose breaking ended. A close that fails counts against the request's tries; a team that
/// moved to another node is not closed in, and its request is let go.
async fn close_ended(node: &Node) -> Result<()> {
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(());
    };
    for one in record.requests.iter().filter(|one| one.to_close) {
        let closed = match node.hosted(&one.rule.org, &one.rule.unit) {
            Some(team) => {
                let close = AgentClose {
                    request: one.id.clone(),
                    note: Some(CLOSE_NOTE.to_owned()),
                };
                Some(
                    node.runtime()
                        .node_close(&team, FROM, close, None)
                        .await
                        .is_ok(),
                )
            }
            None => None,
        };
        let _guard = node.write_lock().lock().await;
        let Ok(now) = node.store().rule_breakings() else {
            return Ok(());
        };
        let (next, word) = match closed {
            Some(true) => (now.clone().without_request(&one.id), "closed"),
            Some(false) => (now.clone().close_failed(&one.id), "close failed"),
            None => (now.clone().without_request(&one.id), "moved"),
        };
        save_changed(node, &now, &next)?;
        log_word(node, &one.rule, word);
    }
    Ok(())
}

fn save_changed(node: &Node, before: &RuleBreakings, next: &RuleBreakings) -> Result<()> {
    match next == before {
        true => Ok(()),
        false => node.store().save_rule_breakings(next),
    }
}

fn log(node: &Node, rule: &RuleOf, said: Said) {
    log_word(node, rule, &said.to_string());
}

/// A log line of a request: its ids and what came of it, never a word of a read or of a runtime.
fn log_word(node: &Node, rule: &RuleOf, word: &str) {
    let line = format!(
        "rule {}/{}/{}/{}: request {word}",
        rule.org, rule.unit, rule.plugin, rule.rule
    );
    node.journal().info("rules", &line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::clock::{format, Duration, OffsetDateTime};
    use agency_proto::Timestamp;

    fn at(minutes: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minutes)
    }

    fn claim(retry_at: Option<i64>) -> Step {
        Step::Claimed {
            at: Timestamp::parse(&format(at(0))).expect("a time"),
            write_id: Some("w1".into()),
            first_call_at: None,
            words: None,
            retry_at: retry_at
                .map(|minutes| Timestamp::parse(&format(at(minutes))).expect("a time")),
        }
    }

    #[test]
    fn a_label_is_made_printable_and_cut_at_80_characters() {
        assert_eq!(cut("App\u{202E}"), "App?");
        let long = "a".repeat(81);
        let cut_long = cut(&long);
        assert_eq!(cut_long.chars().count(), LABEL_MAX);
        assert!(cut_long.ends_with('…') && cut_long.starts_with(&"a".repeat(79)));
        let exact = "é".repeat(LABEL_MAX);
        assert_eq!(
            cut(&exact),
            exact,
            "80 characters are kept whole, whatever their bytes"
        );
    }

    #[test]
    fn a_request_is_called_when_it_waits_or_its_retry_time_came_and_never_while_a_call_is_in_flight(
    ) {
        assert!(is_due(&Step::Waiting, at(0)));
        assert!(!is_due(&Step::Done, at(0)));
        assert!(
            !is_due(&claim(None), at(60)),
            "a claim without a retry time is a call in flight"
        );
        assert!(!is_due(&claim(Some(15)), at(14)));
        assert!(is_due(&claim(Some(15)), at(15)));
    }
}
