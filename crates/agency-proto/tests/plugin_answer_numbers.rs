//! A key made of digits (8 to 10 of them, up to u32::MAX) given to a plugin and answered back as a number: the
//! tripwire reads a number as its decimal text, so the answer is refused and nothing of it is kept.
use agency_proto::plugin::{read_answer, BadAnswer, MAX_OUTPUTS};
use serde_json::json;

const KEY: &str = "4021558913";

#[test]
fn a_key_of_digits_answered_as_a_number_is_not_kept() {
    let answer = json!({
        "parts": [
            { "type": "bars", "items": [{ "label": "pin", "value": 4021558913u32 }] }
        ],
        "measures": []
    });
    let result = read_answer(answer.to_string().as_bytes(), &[KEY]);
    eprintln!("result: {result:?}");
    let kept = result
        .as_ref()
        .map(|kept| serde_json::to_string(kept).unwrap());
    assert!(
        !matches!(&kept, Ok(text) if text.contains(KEY)),
        "the kept answer holds the key: {kept:?}"
    );
}

#[test]
fn an_answer_names_at_most_as_many_outputs_as_a_plugin_has_in_each_list() {
    let names = [
        "unread",
        "nothingToCount",
        "countedElsewhere",
        "noTeamOrRepository",
        "sharedRepository",
    ];
    for name in names {
        let read = |count: usize| {
            let listed: Vec<String> = (0..count).map(|n| format!("out-{n}")).collect();
            let answer = json!({ "parts": [], "measures": [], name: listed });
            read_answer(answer.to_string().as_bytes(), &[KEY]).map(|kept| {
                let lists = [
                    kept.unread,
                    kept.nothing_to_count,
                    kept.counted_elsewhere,
                    kept.no_team_or_repository,
                    kept.shared_repository,
                ];
                lists.map(|list| list.len()).iter().sum::<usize>()
            })
        };
        assert_eq!(read(MAX_OUTPUTS), Ok(MAX_OUTPUTS), "{name}");
        let over = read(MAX_OUTPUTS + 1);
        assert!(matches!(over, Err(BadAnswer::OverLimit(_))), "{name}");
    }
}
