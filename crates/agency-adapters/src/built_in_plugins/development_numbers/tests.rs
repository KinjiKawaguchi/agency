use super::*;
use agency_core::delivery::DevelopmentNumbers;
use agency_core::ports::{NotRead, UnitUnknown};
use agency_proto::explanation::Part;
use agency_proto::plugin::{read_describe, ReadRequest};
use agency_proto::{Id, Timestamp};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// Answers what a test sets, and counts how often it was asked.
struct Source {
    teams: Result<Vec<TeamNumbers>, UnitUnknown>,
    asked: Mutex<u32>,
}

#[async_trait]
impl DevelopmentSource for Source {
    async fn numbers_of(&self, _: &Id, _: &Id) -> Result<Vec<TeamNumbers>, UnitUnknown> {
        *self.asked.lock().unwrap() += 1;
        self.teams.clone()
    }
}

fn read(merges: u32, median: Option<u64>, cost: Option<f64>) -> TeamReading {
    TeamReading::Read(DevelopmentNumbers {
        merges,
        median_seconds_to_ship: median,
        cost_per_item_usd: cost,
    })
}

fn team(name: &str, reading: TeamReading) -> TeamNumbers {
    TeamNumbers {
        team: id(name),
        label: name.to_owned(),
        reading,
    }
}

async fn answer_of(teams: Result<Vec<TeamNumbers>, UnitUnknown>) -> (Value, u32) {
    let source = Arc::new(Source {
        teams,
        asked: Mutex::new(0),
    });
    let plugin = DevelopmentNumbersPlugin::new(source.clone());
    let request = ReadRequest::new(
        id("acme"),
        id("app"),
        BTreeMap::new(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    );
    let bytes = plugin.read(&request, &[]).await.unwrap();
    let asked = *source.asked.lock().unwrap();
    (serde_json::from_slice(&bytes).unwrap(), asked)
}

fn measures(answer: &Value) -> Vec<(String, String)> {
    answer["measures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["id"].as_str().unwrap().to_owned(),
                one["value"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn table(parts: &Value) -> (Vec<String>, Vec<Vec<String>>) {
    let part: Part = serde_json::from_value(parts[0].clone()).unwrap();
    let Part::Table { columns, rows, .. } = part else {
        panic!("the first part is not a table: {parts}");
    };
    (columns, rows)
}

#[tokio::test]
async fn one_source_call_gives_both_renderings_and_the_measures_once() {
    let (answer, asked) = answer_of(Ok(vec![
        team("app", read(4, Some(7200), Some(1.5))),
        team("ios", read(2, Some(176_400), None)),
    ]))
    .await;
    assert_eq!(asked, 1, "one call, not one for each language");
    let (columns, rows) = table(&answer["parts"]);
    assert_eq!(
        columns,
        ["Team", "Merges", "Median time to ship", "Cost per item"]
    );
    assert_eq!(rows[0], ["app", "4", "2 h", "$1.50"]);
    assert_eq!(rows[1], ["ios", "2", "2 d 1 h", "not known"]);
    let (columns, rows) = table(&answer["translations"]["ja"]);
    assert_eq!(
        columns,
        [
            "チーム",
            "マージ",
            "リードタイムの中央値",
            "1 件あたりの費用"
        ]
    );
    assert_eq!(rows[0], ["app", "4", "2 時間", "$1.50"]);
    assert_eq!(rows[1], ["ios", "2", "2 日 1 時間", "不明"]);
    assert_eq!(
        answer["translations"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["ja"]
    );
    assert_eq!(
        measures(&answer),
        [
            ("merges".to_owned(), "6".to_owned()),
            ("ship-seconds".to_owned(), "176400".to_owned())
        ]
    );
}

#[tokio::test]
async fn a_measure_is_given_only_when_every_team_was_read_and_has_the_number() {
    let cases = [
        // A team with no merge has no time: the merges are known, the time is not.
        (
            vec![
                team("a", read(3, Some(60), None)),
                team("b", read(0, None, None)),
            ],
            vec![("merges", "3")],
        ),
        // A team on another node, or not read: no measure at all.
        (
            vec![
                team("a", read(3, Some(60), None)),
                team("b", TeamReading::OnAnotherNode),
            ],
            vec![],
        ),
        (
            vec![
                team("a", read(3, Some(60), None)),
                team("b", TeamReading::NotRead(NotRead::NotAvailable)),
            ],
            vec![],
        ),
        (vec![], vec![]),
    ];
    for (teams, expected) in cases {
        let (answer, _) = answer_of(Ok(teams)).await;
        let expected: Vec<(String, String)> = expected
            .into_iter()
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .collect();
        assert_eq!(measures(&answer), expected, "{answer}");
    }
}

#[tokio::test]
async fn the_slowest_team_gives_the_time_to_ship_and_merges_are_added_up() {
    let (answer, _) = answer_of(Ok(vec![
        team("a", read(1, Some(100), None)),
        team("b", read(2, Some(300), None)),
        team("c", read(4, Some(200), None)),
    ]))
    .await;
    assert_eq!(
        measures(&answer),
        [
            ("merges".to_owned(), "7".to_owned()),
            ("ship-seconds".to_owned(), "300".to_owned())
        ]
    );
}

#[tokio::test]
async fn a_team_that_is_not_here_or_not_read_is_named_in_both_languages() {
    let (answer, _) = answer_of(Ok(vec![
        team("a", TeamReading::OnAnotherNode),
        team("b", TeamReading::NotRead(NotRead::NoRepositories)),
        team("c", TeamReading::NotRead(NotRead::NotAvailable)),
    ]))
    .await;
    let (_, rows) = table(&answer["parts"]);
    assert_eq!(
        rows[0],
        ["a", "on another node", "on another node", "on another node"]
    );
    assert_eq!(rows[1], ["b", "not known", "not known", "not known"]);
    assert_eq!(
        answer["parts"][1]["text"],
        "Not read: b (no repository is set), c (its numbers could not be read)."
    );
    let (_, rows) = table(&answer["translations"]["ja"]);
    assert_eq!(rows[0], ["a", "別のノード", "別のノード", "別のノード"]);
    assert_eq!(
        answer["translations"]["ja"][1]["text"],
        "読めなかったチーム: b (リポジトリが設定されていません)、c (数字を読めませんでした)。"
    );
}

#[tokio::test]
async fn a_unit_with_no_team_says_so_and_a_unit_the_node_does_not_know_fails() {
    let (answer, _) = answer_of(Ok(vec![])).await;
    assert_eq!(answer["parts"][0]["text"], "No team in this unit.");
    assert_eq!(
        answer["translations"]["ja"][0]["text"],
        "このチームに、エージェントのチームはありません。"
    );
    let plugin = DevelopmentNumbersPlugin::new(Arc::new(Source {
        teams: Err(UnitUnknown),
        asked: Mutex::new(0),
    }));
    let request = ReadRequest::new(
        id("acme"),
        id("nowhere"),
        BTreeMap::new(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    );
    assert_eq!(plugin.read(&request, &[]).await, Err(PluginFailure::Failed));
}

#[test]
fn a_time_is_said_in_minutes_hours_or_days_at_each_edge() {
    use super::super::development_words::{time_words, Language::*};
    let cases = [
        (0, "0 min", "0 分"),
        (59 * 60, "59 min", "59 分"),
        (60 * 60, "1 h", "1 時間"),
        (90 * 60, "1 h 30 min", "1 時間 30 分"),
        (47 * 3600 + 59 * 60, "47 h 59 min", "47 時間 59 分"),
        (48 * 3600, "2 d", "2 日"),
        (49 * 3600, "2 d 1 h", "2 日 1 時間"),
    ];
    for (seconds, english, japanese) in cases {
        assert_eq!(time_words(seconds, English), english, "{seconds}");
        assert_eq!(time_words(seconds, Japanese), japanese, "{seconds}");
    }
}

#[test]
fn the_plugin_states_its_id_its_words_no_keys_and_a_describe_the_node_takes() {
    let plugin = DevelopmentNumbersPlugin::new(Arc::new(Source {
        teams: Ok(vec![]),
        asked: Mutex::new(0),
    }));
    assert_eq!(plugin.id().as_str(), "agency-development-numbers");
    assert_eq!(plugin.key_count(), 0);
    assert!((1..=80).contains(&plugin.label().chars().count()));
    assert!((1..=200).contains(&plugin.reads().chars().count()));
    let described = serde_json::to_vec(&plugin.describe()).unwrap();
    let taken = read_describe(&described, &[]).expect("the node takes its describe");
    let rules: Vec<_> = taken
        .rules
        .iter()
        .map(|rule| (rule.id.as_str(), rule.measure.as_str()))
        .collect();
    assert_eq!(
        rules,
        [
            ("merges-at-least", "merges"),
            ("ship-time-at-most", "ship-seconds")
        ]
    );
    assert!(taken.settings.is_empty());
}
