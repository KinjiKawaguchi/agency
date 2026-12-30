use super::*;
use crate::org::Root;
use crate::org_units::{lift, Agent, OrgUnit};
use crate::root_approval::draft_words;
use crate::AccountKey;
use proptest::prelude::*;

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

/// Acme in units: `app` under `product`, each with a weekly budget of 500, and two agents.
fn newest() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-12-29T12:00:00Z".into(),
    );
    let mut body = lift(&flat).unwrap();
    for unit in ["product", "app"] {
        let mut one = OrgUnit::new(id(unit), unit.to_owned());
        one.weekly_budget_usd = Some(500);
        body.units_mut().push(one);
    }
    body.with_agents(vec![
        Agent::new(id("lead"), "Lead", Some(id("app"))),
        Agent::new(id("scout"), "Scout", Some(id("app"))),
    ])
}

fn edited(edit: impl FnOnce(&mut serde_json::Value)) -> OrgDefinition {
    let mut body = serde_json::to_value(newest()).unwrap();
    edit(&mut body);
    serde_json::from_value(body).unwrap()
}

#[test]
fn a_code_is_the_first_twelve_characters_in_three_groups() {
    assert_eq!(draft_code(&"0123456789abcdef".repeat(4)), "0123-4567-89ab");
}

#[test]
fn each_line_has_the_custody_its_change_needs_alone() {
    let draft = edited(|body| {
        body["agents"].as_array_mut().unwrap().remove(1);
        body["units"][0]["weeklyBudgetUsd"] = 600.into();
        body["units"][1]["label"] = "Mobile app".into();
    });
    let current = newest();
    let lines = draft_words_by_custody(&current, &draft, &OrgPast::of([&current])).unwrap();
    let said: Vec<(&str, Custody)> = lines.iter().map(|(l, c)| (l.as_str(), *c)).collect();
    assert_eq!(
        said,
        [
            (
                r#"agents[scout]: remove {"id":"scout","label":"Scout","unit":"app"}"#,
                Custody::Browser
            ),
            (
                r#"units[app].label: "app" → "Mobile app""#,
                Custody::Browser
            ),
            (
                "units[product].weeklyBudgetUsd: 500 → 600",
                Custody::Hardware
            ),
        ]
    );
}

#[test]
fn the_prompt_weighs_an_added_id_against_every_kept_version() {
    let current = newest();
    let mut prior = current.clone();
    prior.units_mut().push(OrgUnit::new(id("web"), "Old"));
    let mut draft = current.clone();
    draft.units_mut().push(OrgUnit::new(id("web"), "New"));
    let added = |past: &OrgPast| {
        let lines = draft_words_by_custody(&current, &draft, past).unwrap();
        assert_eq!(lines.len(), 1);
        lines[0].1
    };
    assert_eq!(added(&OrgPast::of([&current])), Custody::Browser);
    assert_eq!(added(&OrgPast::of([&prior, &current])), Custody::Hardware);
    assert_eq!(added(&OrgPast::unknown()), Custody::Hardware);

    // The budget increase requires hardware even when the new unit alone does not.
    draft.units_mut()[0].weekly_budget_usd = Some(600);
    let mixed = |past: &OrgPast| {
        let lines = draft_words_by_custody(&current, &draft, past).unwrap();
        assert_eq!(lines.len(), 2);
        lines
            .into_iter()
            .find(|(line, _)| line.starts_with("units[web]"))
            .unwrap()
            .1
    };
    assert_eq!(mixed(&OrgPast::of([&current])), Custody::Browser);
    assert_eq!(mixed(&OrgPast::of([&prior, &current])), Custody::Hardware);
    assert_eq!(mixed(&OrgPast::unknown()), Custody::Hardware);
}

#[test]
fn no_line_needs_more_than_the_draft() {
    let draft = edited(|body| body["units"][0]["weeklyBudgetUsd"] = 300.into());
    let current = newest();
    let lines = draft_words_by_custody(&current, &draft, &OrgPast::of([&current])).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].1, Custody::Browser);
}

#[test]
fn entries_that_change_places_weigh_as_the_draft_does() {
    let draft = edited(|body| body["units"].as_array_mut().unwrap().reverse());
    let current = newest();
    let lines = draft_words_by_custody(&current, &draft, &OrgPast::of([&current])).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].1, Custody::Hardware);
}

#[test]
fn a_draft_no_device_approves_has_no_lines() {
    let draft = edited(|body| {
        body["root"]["publicKey"] =
            serde_json::to_value(AccountKey::from_seed([2; 32]).public()).unwrap();
    });
    let current = newest();
    assert_eq!(
        draft_words_by_custody(&current, &draft, &OrgPast::of([&current])),
        Err(NeverApproved::RootKeys)
    );
}

#[test]
fn a_delegation_to_a_person_names_the_unit_and_holder() {
    let before = newest();
    let mut after = before.clone();
    after.root.delegations.push(crate::unit_keys::Delegation {
        unit: id("app"),
        account: id("alice"),
        public_key: AccountKey::from_seed([5; 32]).public(),
        units: 2,
        agents: 2,
    });
    let words = draft_prompt_words(&before, &after, &OrgPast::of([&before])).unwrap();
    assert_eq!(
        words.ordered(),
        (
            1,
            vec!["add person delegation: unit app, holder alice; terms in the app".into()],
        )
    );
}

#[test]
fn a_draft_names_each_revoked_key_in_the_prompt() {
    let mut before = newest();
    let agent_key = AccountKey::from_seed([6; 32]).public();
    let other_key = AccountKey::from_seed([7; 32]).public();
    before
        .root
        .agent_delegations
        .push(crate::agent_unit_keys::AgentDelegation::new(
            id("app"),
            id("scout"),
            agent_key.clone(),
        ));
    let mut after = before.clone();
    after.root.agent_delegations.clear();
    after.revoked = vec![agent_key, other_key.clone()];
    let (_, lines) = draft_prompt_words(&before, &after, &OrgPast::of([&before]))
        .unwrap()
        .ordered();
    assert!(lines.contains(&"revoke agent key: unit app, holder scout".to_owned()));
    assert!(lines.contains(&format!("revoke key {}", String::from(other_key))));
}

proptest! {
    /// The lines are those of `draft_words`, in their order, and some line needs what the whole draft needs: sorting them
    /// by custody never hides that the hardware is asked for.
    #[test]
    fn the_lines_are_the_words_and_one_needs_what_the_draft_needs(
        labels in prop::collection::vec("[a-z]{1,8}", 2),
        budgets in prop::collection::vec(1u32..1000, 2),
        is_agent_removed in any::<bool>(),
        is_unit_added in any::<bool>(),
    ) {
        let draft = edited(|body| {
            for at in 0..2 {
                body["units"][at]["label"] = labels[at].clone().into();
                body["units"][at]["weeklyBudgetUsd"] = budgets[at].into();
            }
            if is_agent_removed {
                body["agents"].as_array_mut().unwrap().remove(0);
            }
            if is_unit_added {
                let added = serde_json::json!({ "id": "web", "label": "Web" });
                body["units"].as_array_mut().unwrap().push(added);
            }
        });
        let newest = newest();
        let past = OrgPast::of([&newest]);
        let lines = draft_words_by_custody(&newest, &draft, &past).unwrap();
        let said: Vec<String> = lines.iter().map(|(line, _)| line.clone()).collect();
        prop_assert_eq!(said, draft_words(&newest, &draft));
        let whole = approval_custody_needed(&newest, &draft, &past).unwrap();
        let most = lines.iter().map(|(_, custody)| custody.rank()).max();
        prop_assert!(most.is_none() || most == Some(whole.rank()));
    }
}
