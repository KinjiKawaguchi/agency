use super::*;
use agency_core::ports::UnitUnknown;
use agency_proto::plugin::{read_answer, ReadAnswer};
use agency_proto::{Date, Timestamp};
use std::collections::BTreeMap;

struct Fixed(Result<WeeklyLimit, UnitUnknown>);

#[async_trait]
impl NodeNumbersSource for Fixed {
    async fn weekly_limit(&self, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown> {
        // The org and unit of the request, and no other.
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "product"));
        self.0.clone()
    }
}

async fn read(
    source: Result<WeeklyLimit, UnitUnknown>,
) -> Result<(String, ReadAnswer), PluginFailure> {
    let plugin = NodeNumbersPlugin::new(Arc::new(Fixed(source)));
    let request = ReadRequest::new(
        id("acme"),
        id("product"),
        BTreeMap::new(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    );
    let bytes = plugin.read(&request, &[]).await?;
    let answer = read_answer(&bytes, &[]).expect("the node takes the answer");
    Ok((String::from_utf8(bytes).unwrap(), answer))
}

fn day(date: &str, percent: u32) -> LimitDay {
    LimitDay {
        date: Date::parse(date).unwrap(),
        percent,
    }
}

#[tokio::test]
async fn each_finished_day_gives_its_share_and_the_panel_says_the_last() {
    let days = vec![day("2026-11-22", 30), day("2026-11-23", 42)];
    let (body, answer) = read(Ok(WeeklyLimit::Read(days))).await.unwrap();
    let given: Vec<_> = answer
        .numbers
        .iter()
        .map(|one| (one.output.as_str(), one.date.as_str(), one.value.as_str()))
        .collect();
    assert_eq!(
        given,
        [
            ("weekly-limit-used", "2026-11-22", "30"),
            ("weekly-limit-used", "2026-11-23", "42"),
        ]
    );
    for words in ["42%", "Weekly usage limit used", "使った週の枠の割合"] {
        assert!(body.contains(words), "{words}: {body}");
    }
}

#[tokio::test]
async fn no_day_and_a_unit_below_another_give_no_number_and_say_why() {
    for (source, words) in [
        (
            WeeklyLimit::Read(vec![]),
            "No reading of a finished day yet.",
        ),
        (
            WeeklyLimit::NotTheTopUnit,
            "Attach this plugin to a top unit.",
        ),
    ] {
        let (body, answer) = read(Ok(source)).await.unwrap();
        assert!(body.contains(words), "{words}: {body}");
        assert!(answer.numbers.is_empty());
    }
}

#[tokio::test]
async fn a_unit_the_node_does_not_know_is_a_failed_call() {
    assert_eq!(
        read(Err(UnitUnknown)).await.map(|_| ()),
        Err(PluginFailure::Failed)
    );
}

#[test]
fn the_one_output_is_a_percent() {
    let plugin = NodeNumbersPlugin::new(Arc::new(Fixed(Err(UnitUnknown))));
    let outputs = plugin.describe().outputs;
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].unit, KpiUnit::Percent);
}
