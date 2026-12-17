//! Builders of the vectors of an agent's settings and a team's practices (agency#4633): a version that says them,
//! and versions every node refuses for their form.
#![allow(dead_code)]
use super::*;
use agency_proto::agent_settings::RunsOn;

/// The version after `orgInUnits` that gives the agent `lead` a job, a brief and what it runs on, and the team `ios`
/// its practices, signed by the root key.
pub fn org_with_agent_settings(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let body = with_settings(in_units, Some(runs_on()), BRIEF, PRACTICES);
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Three versions after `orgInUnits`, each signed by the root key, that every node refuses: a brief with a
/// right-to-left override in it, practices with an escape character, and a product written in capitals.
pub fn org_with_refused_agent_settings(
    root: &AccountKey,
    in_units: &SignedOrg,
) -> serde_json::Value {
    let refused = |body: OrgDefinition, reason: &str| {
        let why = body.validate().unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    serde_json::json!({
        "hiddenInBrief": refused(
            with_settings(in_units, Some(runs_on()), "Review every pull request.\u{202E}", PRACTICES),
            "a brief holds a control character",
        ),
        "controlInPractices": refused(
            with_settings(in_units, Some(runs_on()), BRIEF, "Merge through the queue.\u{1b}[2J"),
            "a team's practices holds a control character",
        ),
        "productInCapitals": refused(
            with_settings(in_units, Some(RunsOn::new("Claude-Code")), BRIEF, PRACTICES),
            "a product is 1 to 40 lowercase letters",
        ),
    })
}

const BRIEF: &str = "Review every pull request of the team.\nNever merge by hand.";
const PRACTICES: &str = "Take the top ticket of the board.\n\tOne pull request for each ticket.";

fn runs_on() -> RunsOn {
    RunsOn::new("claude-code")
        .with_model(Some("claude-opus-5-5".into()))
        .with_effort(Some("high".into()))
}

fn with_settings(
    in_units: &SignedOrg,
    runs_on: Option<RunsOn>,
    brief: &str,
    practices: &str,
) -> OrgDefinition {
    let body = OrgDefinition::successor_of(in_units, AT.into());
    let agents = body
        .agents()
        .iter()
        .map(|agent| {
            if agent.id != id("lead") {
                return agent.clone();
            }
            agent
                .clone()
                .with_job(Some("Reviewer".into()))
                .with_brief(Some(brief.into()))
                .with_runs_on(runs_on.clone())
        })
        .collect();
    let mut body = body.with_agents(agents);
    for unit in body.units_mut() {
        if unit.id == id("ios") {
            *unit = unit.clone().with_practices(Some(practices.into()));
        }
    }
    body
}
