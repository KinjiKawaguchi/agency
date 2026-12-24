//! The limits of the node's prompts, over any order of confirms, answers and time.

use super::*;
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Step {
    Confirm { seat: u8, held: u8 },
    Answer { is_allowed: bool },
    Wait(i64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0..3u8, 0..3u8).prop_map(|(seat, held)| Step::Confirm { seat, held }),
        any::<bool>().prop_map(|is_allowed| Step::Answer { is_allowed }),
        prop_oneof![0..90i64, 500..700i64].prop_map(Step::Wait),
    ]
}

proptest! {
    #[test]
    fn prompts_keep_their_limits(steps in prop::collection::vec(step(), 1..80)) {
        let mut prompts = Prompts::default();
        let mut now = OffsetDateTime::UNIX_EPOCH;
        let mut up: Option<(String, String)> = None;
        let mut shown: Vec<OffsetDateTime> = vec![];
        let mut refused: HashMap<String, OffsetDateTime> = HashMap::new();
        for step in steps {
            match step {
                Step::Confirm { seat, held } => {
                    // A seat's held change is another one for each claim of the seat; the pause is the seat's.
                    let (claim, held) = (seat.to_string(), format!("{seat}-{held}"));
                    let went_up = prompts.show(&held, &claim, now);
                    let in_a_minute = shown.iter().filter(|at| now - **at < Duration::minutes(1)).count();
                    let is_paused = refused.get(&claim).is_some_and(|at| now - *at < Duration::minutes(10));
                    prop_assert_eq!(went_up, up.is_none() && in_a_minute < 3 && !is_paused);
                    if went_up {
                        shown.push(now);
                        up = Some((claim, held));
                    }
                }
                Step::Answer { is_allowed } => {
                    if let Some((claim, _)) = up.take() {
                        prompts.close(&claim, (!is_allowed).then_some(now));
                        if !is_allowed {
                            refused.insert(claim, now);
                        }
                    }
                }
                Step::Wait(seconds) => now += Duration::seconds(seconds),
            }
        }
    }
}
