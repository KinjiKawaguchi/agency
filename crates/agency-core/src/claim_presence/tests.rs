//! The limits of the node's prompts, over any order of confirms, answers and time.

use super::*;
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Step {
    Confirm(u8),
    Answer { is_allowed: bool },
    Wait(i64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0..5u8).prop_map(Step::Confirm),
        any::<bool>().prop_map(|is_allowed| Step::Answer { is_allowed }),
        prop_oneof![0..90i64, 500..700i64].prop_map(Step::Wait),
    ]
}

proptest! {
    #[test]
    fn prompts_keep_their_limits(steps in prop::collection::vec(step(), 1..80)) {
        let mut prompts = Prompts::default();
        let mut now = OffsetDateTime::UNIX_EPOCH;
        let mut up: Option<String> = None;
        let mut shown: Vec<OffsetDateTime> = vec![];
        let mut refused: HashMap<String, OffsetDateTime> = HashMap::new();
        for step in steps {
            match step {
                Step::Confirm(claim) => {
                    let held = claim.to_string();
                    let went_up = prompts.show(&held, now);
                    let in_a_minute = shown.iter().filter(|at| now - **at < Duration::minutes(1)).count();
                    let is_paused = refused.get(&held).is_some_and(|at| now - *at < Duration::minutes(10));
                    prop_assert_eq!(went_up, up.is_none() && in_a_minute < 3 && !is_paused);
                    if went_up {
                        shown.push(now);
                        up = Some(held);
                    }
                }
                Step::Answer { is_allowed } => {
                    if let Some(held) = up.take() {
                        prompts.close(&held, (!is_allowed).then_some(now));
                        if !is_allowed {
                            refused.insert(held, now);
                        }
                    }
                }
                Step::Wait(seconds) => now += Duration::seconds(seconds),
            }
        }
    }
}
