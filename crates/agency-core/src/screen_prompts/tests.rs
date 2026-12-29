//! The limits of the node's prompts, over any order of requests, answers and time.

use super::*;
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Step {
    Ask { org: u8, about: u8 },
    Answer { is_allowed: bool },
    Wait(i64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0..3u8, 0..3u8).prop_map(|(org, about)| Step::Ask { org, about }),
        any::<bool>().prop_map(|is_allowed| Step::Answer { is_allowed }),
        prop_oneof![0..90i64, 500..700i64].prop_map(Step::Wait),
    ]
}

proptest! {
    #[test]
    fn prompts_keep_their_limits(steps in prop::collection::vec(step(), 1..80)) {
        let mut prompts = Prompts::default();
        let mut now = OffsetDateTime::UNIX_EPOCH;
        let mut up: Option<Id> = None;
        let mut shown: Vec<OffsetDateTime> = vec![];
        let mut refused: HashMap<Id, OffsetDateTime> = HashMap::new();
        for step in steps {
            match step {
                Step::Ask { org, about } => {
                    // The pause is the org's, whatever is asked about: a claim, another one, or a draft.
                    let (org, about) = (Id::parse(&format!("org-{org}")).unwrap(), about.to_string());
                    let went_up = prompts.show(&about, &org, now);
                    let in_a_minute = shown.iter().filter(|at| now - **at < Duration::minutes(1)).count();
                    let is_paused = refused.get(&org).is_some_and(|at| now - *at < Duration::minutes(10));
                    prop_assert_eq!(went_up, up.is_none() && in_a_minute < 3 && !is_paused);
                    if went_up {
                        shown.push(now);
                        prop_assert!(prompts.is_up_for(&about));
                        up = Some(org);
                    }
                }
                Step::Answer { is_allowed } => {
                    if let Some(org) = up.take() {
                        prompts.close(&org, (!is_allowed).then_some(now));
                        prop_assert!(!prompts.is_up());
                        if !is_allowed {
                            refused.insert(org, now);
                        }
                    }
                }
                Step::Wait(seconds) => now += Duration::seconds(seconds),
            }
        }
        // Once nothing is up, the time it says is the first at which a prompt goes up.
        if up.is_none() {
            let org = Id::parse("org-0").unwrap();
            if let Some(at) = prompts.next_at(&org, now) {
                prop_assert!(!prompts.may_show(&org, at - Duration::seconds(1)));
                prop_assert!(prompts.may_show(&org, at));
            }
        }
    }
}
