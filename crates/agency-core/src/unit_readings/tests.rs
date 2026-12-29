use super::*;
use agency_proto::Date;
use proptest::prelude::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The time of the `step`th second of a day.
fn at(step: u8) -> Timestamp {
    Timestamp::parse(&format!("2026-11-01T00:00:{step:02}Z")).unwrap()
}

fn link() -> KeptSource {
    KeptSource {
        org: id("acme"),
        kpi: id("open-work"),
        unit: id("app"),
        plugin: id("deps"),
        output: id("open"),
    }
}

/// A number of the KPI `kpi` for a day, from a source, entered at a second.
fn number(kpi: &str, day: u8, source: Option<&str>, entered: u8, value: f64) -> Observation {
    Observation {
        kpi: id(kpi),
        date: Date::parse(&format!("2026-10-{day:02}")).unwrap(),
        value,
        source: source.map_or(Source::Manual, |name| Source::Connector {
            name: name.into(),
        }),
        entered_at: at(entered),
        entered_by: id("alice"),
        note: None,
    }
}

fn values(numbers: &[Observation]) -> Vec<f64> {
    numbers.iter().map(|one| one.value).collect()
}

#[test]
fn only_the_days_the_units_plugin_gave_a_number_for_are_the_units() {
    let numbers = [
        number("open-work", 1, None, 1, 1.0),
        number("open-work", 2, Some("deps"), 1, 2.0),
        number("open-work", 3, Some("audit"), 1, 3.0),
        number("revenue", 4, Some("deps"), 1, 4.0),
    ];
    assert_eq!(
        values(&own_numbers(&numbers, &link(), CountedFrom::After(0))),
        [2.0]
    );
    assert_eq!(own_numbers(&numbers, &link(), CountedFrom::Nothing), []);
}

#[test]
fn a_correction_by_hand_of_the_plugins_day_counts() {
    let numbers = [
        number("open-work", 2, Some("deps"), 1, 2.0),
        number("open-work", 2, None, 2, 5.0),
    ];
    assert_eq!(
        values(&own_numbers(&numbers, &link(), CountedFrom::After(0))),
        [5.0]
    );
}

#[test]
fn a_moved_link_counts_only_the_numbers_entered_after_it_was_made() {
    // All in one second, and another KPI's between them: the KPI's own order is what counts.
    let numbers = [
        number("open-work", 1, Some("deps"), 5, 1.0),
        number("revenue", 1, Some("deps"), 5, 9.0),
        number("open-work", 2, Some("deps"), 5, 2.0),
        number("open-work", 3, Some("deps"), 5, 3.0),
    ];
    assert_eq!(
        values(&own_numbers(&numbers, &link(), CountedFrom::After(1))),
        [2.0, 3.0]
    );
}

#[test]
fn the_recent_numbers_are_those_of_the_last_ninety_days() {
    let dated = |date: &str| Observation {
        date: Date::parse(date).unwrap(),
        ..number("open-work", 1, Some("deps"), 1, 1.0)
    };
    let numbers = [dated("2026-08-03"), dated("2026-08-04")];
    let today = calendar_day(&Date::parse("2026-11-01").unwrap()).unwrap();
    assert_eq!(recent(&numbers, today), [numbers[1].clone()]);
}

fn any_number() -> impl Strategy<Value = Observation> {
    let source = prop_oneof![Just(None), Just(Some("deps")), Just(Some("audit"))];
    let kpi = prop_oneof![Just("open-work"), Just("revenue")];
    (kpi, 1u8..6, source, 0u8..10, 0u8..100).prop_map(|(kpi, day, source, entered, value)| {
        number(kpi, day, source, entered, f64::from(value))
    })
}

proptest! {
    /// Whatever the org holds and in whatever order, a unit's numbers are of the link's KPI, one for a day, oldest
    /// first, and each of a day for which the link's plugin entered a number after those the link's start leaves out.
    #[test]
    fn a_units_number_is_of_a_day_its_plugin_gave(
        numbers in prop::collection::vec(any_number(), 0..30),
        left_out in 0usize..10,
    ) {
        let own = own_numbers(&numbers, &link(), CountedFrom::After(left_out));
        let plugin = Source::Connector { name: "deps".into() };
        let counted: Vec<&Observation> =
            numbers.iter().filter(|one| one.kpi == link().kpi).skip(left_out).collect();
        for one in &own {
            prop_assert_eq!(&one.kpi, &link().kpi);
            let is_given = counted
                .iter()
                .any(|given| given.date == one.date && given.source == plugin);
            prop_assert!(is_given);
        }
        prop_assert!(own.windows(2).all(|pair| pair[0].date.as_str() < pair[1].date.as_str()));
    }
}
