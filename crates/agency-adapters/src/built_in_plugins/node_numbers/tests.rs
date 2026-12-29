use super::*;
use agency_core::ports::UnitUnknown;
use agency_proto::plugin::{read_answer, ReadAnswer};
use agency_proto::{Date, Timestamp};
use std::collections::BTreeMap;

struct Fixed(Result<WeeklyLimit, UnitUnknown>, ReleaseArrivals);

#[async_trait]
impl NodeNumbersSource for Fixed {
    async fn release_arrivals(&self, org: &Id, unit: &Id) -> Result<ReleaseArrivals, UnitUnknown> {
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "product"));
        self.0.clone().map(|_| self.1.clone())
    }

    async fn weekly_limit(&self, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown> {
        // The org and unit of the request, and no other.
        assert_eq!((org.as_str(), unit.as_str()), ("acme", "product"));
        self.0.clone()
    }
}

async fn read(
    source: Result<WeeklyLimit, UnitUnknown>,
) -> Result<(String, ReadAnswer), PluginFailure> {
    read_with(source, ReleaseArrivals::NotTheTopUnit).await
}

async fn read_with(
    source: Result<WeeklyLimit, UnitUnknown>,
    arrivals: ReleaseArrivals,
) -> Result<(String, ReadAnswer), PluginFailure> {
    let plugin = NodeNumbersPlugin::new(Arc::new(Fixed(source, arrivals)));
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

#[tokio::test]
async fn each_day_releases_arrived_on_gives_its_median_and_the_panel_says_the_last() {
    let arrived = |date: &str, seconds, releases| ArrivalDay {
        date: Date::parse(date).unwrap(),
        seconds,
        releases,
    };
    let days = vec![
        arrived("2026-11-20", 60, 1),
        arrived("2026-11-22", 7_200, 3),
    ];
    let limit = Ok(WeeklyLimit::Read(vec![]));
    let (body, answer) = read_with(limit, ReleaseArrivals::Read(days)).await.unwrap();
    let given: Vec<_> = answer
        .numbers
        .iter()
        .map(|one| (one.output.as_str(), one.date.as_str(), one.value.as_str()))
        .collect();
    assert_eq!(
        given,
        [
            ("release-arrival-seconds", "2026-11-20", "60"),
            ("release-arrival-seconds", "2026-11-22", "7200"),
        ]
    );
    let two_hours = time_words(7_200, Language::English);
    for words in [
        "Releases that reached your nodes on 2026-11-22",
        &two_hours,
        "2026-11-22 にノードに届いた release",
    ] {
        assert!(body.contains(words), "{words}: {body}");
    }
}

#[tokio::test]
async fn releases_that_cannot_be_told_of_give_no_number_and_say_so() {
    for (arrivals, words, unread) in [
        (
            ReleaseArrivals::NotRead,
            "could not be read",
            &["release-arrival-seconds"][..],
        ),
        (
            ReleaseArrivals::Read(vec![]),
            "No release is known to have reached your nodes yet.",
            &[],
        ),
    ] {
        let limit = Ok(WeeklyLimit::Read(vec![]));
        let (body, answer) = read_with(limit, arrivals).await.unwrap();
        assert!(body.contains(words), "{words}: {body}");
        assert!(answer.numbers.is_empty());
        let named: Vec<&str> = answer.unread.iter().map(|one| one.as_str()).collect();
        assert_eq!(named, unread);
    }
}

#[test]
fn the_outputs_are_a_percent_and_a_time() {
    let source = Fixed(Err(UnitUnknown), ReleaseArrivals::NotRead);
    let outputs = NodeNumbersPlugin::new(Arc::new(source)).describe().outputs;
    let units: Vec<KpiUnit> = outputs.into_iter().map(|one| one.unit).collect();
    assert_eq!(units, [KpiUnit::Percent, KpiUnit::Seconds]);
}

#[tokio::test]
async fn days_held_back_leave_the_known_ones_and_name_the_output_unread() {
    let days = vec![ArrivalDay {
        date: Date::parse("2026-11-20").unwrap(),
        seconds: 60,
        releases: 1,
    }];
    let limit = Ok(WeeklyLimit::Read(vec![]));
    let (body, answer) = read_with(limit, ReleaseArrivals::Held(days)).await.unwrap();
    assert_eq!(answer.numbers.len(), 1);
    let named: Vec<&str> = answer.unread.iter().map(|one| one.as_str()).collect();
    assert_eq!(named, ["release-arrival-seconds"]);
    let words = "Releases that reached your nodes on 2026-11-20";
    assert!(body.contains(words), "{body}");
}
