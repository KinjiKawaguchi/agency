//! The custody rule of a team's talk (agency#2736), over every list of up to five custodies.
//!
//! Proved here: `check_talk_custody` takes a list exactly when it holds `hardware`, holds no `file`, and names each
//! custody once in rank order; and, between two lists it takes, `talk_custody_needs_presence` holds exactly when the
//! change lets a custody write that could not before. Assumed: the root's node holds every change this answers `true`
//! for (the node's tests), and the definition is checked with `check_talk_custody` before a version is taken
//! (`a_definition_with_a_talk_the_rule_refuses_is_refused` in `org_units`).
use super::*;
use proptest::prelude::*;

fn custody() -> impl Strategy<Value = Custody> {
    prop_oneof![
        Just(Custody::Hardware),
        Just(Custody::Browser),
        Just(Custody::File)
    ]
}

fn list() -> impl Strategy<Value = Vec<Custody>> {
    prop::collection::vec(custody(), 0..=5)
}

/// The lists the rule takes, said by its parts rather than by the two lists the check matches.
fn is_taken(list: &[Custody]) -> bool {
    let holds_hardware = list.contains(&Custody::Hardware);
    let holds_no_file = !list.contains(&Custody::File);
    let in_rank_order_each_once = list.windows(2).all(|two| two[0].rank() > two[1].rank());
    holds_hardware && holds_no_file && in_rank_order_each_once
}

proptest! {
    #[test]
    fn a_list_is_taken_exactly_when_it_holds_hardware_no_file_and_each_once_in_rank_order(list in list()) {
        prop_assert_eq!(check_talk_custody(&list).is_ok(), is_taken(&list), "{:?}", list);
    }
}

/// Every list of up to five custodies: 364 of them, few enough to go through all.
fn every_list() -> Vec<Vec<Custody>> {
    let all = [Custody::Hardware, Custody::Browser, Custody::File];
    let mut lists = vec![vec![]];
    let mut last = vec![vec![]];
    for _ in 0..5 {
        last = last
            .iter()
            .flat_map(|list: &Vec<Custody>| all.map(|one| [list.clone(), vec![one]].concat()))
            .collect();
        lists.extend(last.clone());
    }
    lists
}

#[test]
fn a_change_between_lists_the_rule_takes_waits_for_presence_exactly_when_another_custody_may_write()
{
    let lists = every_list();
    assert_eq!(lists.len(), 364);
    for list in &lists {
        assert_eq!(check_talk_custody(list).is_ok(), is_taken(list), "{list:?}");
    }
    let taken: Vec<_> = lists.into_iter().filter(|list| is_taken(list)).collect();
    assert_eq!(taken.len(), 2, "{taken:?}");
    for before in &taken {
        for after in &taken {
            let widens = after.iter().any(|one| !before.contains(one));
            assert_eq!(
                talk_custody_needs_presence(before, after),
                widens,
                "{before:?} to {after:?}"
            );
        }
    }
}

#[test]
fn the_default_is_a_list_the_rule_takes_and_browsers_are_a_widening_of_it() {
    assert!(check_talk_custody(&DEFAULT_TALK_CUSTODY).is_ok());
    let browsers = [Custody::Hardware, Custody::Browser];
    assert!(talk_custody_needs_presence(
        &DEFAULT_TALK_CUSTODY,
        &browsers
    ));
    assert!(!talk_custody_needs_presence(
        &browsers,
        &DEFAULT_TALK_CUSTODY
    ));
}

#[test]
fn a_file_is_named_in_the_refusal() {
    let error = check_talk_custody(&[Custody::Hardware, Custody::File]).unwrap_err();
    assert!(error.contains("file"), "{error}");
}

#[test]
fn a_refusal_names_a_file_exactly_when_the_list_holds_one() {
    for list in every_list() {
        let Err(error) = check_talk_custody(&list) else {
            continue;
        };
        assert_eq!(
            error.contains("file"),
            list.contains(&Custody::File),
            "{list:?}: {error}"
        );
    }
}
