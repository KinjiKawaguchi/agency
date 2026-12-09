use super::*;
use serde_json::Value;

const SAMPLE: &str = include_str!("../../../../testdata/evaluation.sample.json");

fn sample() -> Evaluation {
    serde_json::from_str(SAMPLE).unwrap()
}

fn acme() -> Id {
    Id::parse("acme").unwrap()
}

/// Names that are made of the characters a repository name may have, and are still no repository: a part that is
/// `.` or `..` is a path step, and would send a link or a request path elsewhere.
const DOT_NAMES: [&str; 5] = ["../app", "acme/..", "./web", "acme/.", "../.."];

#[test]
fn a_new_feature_part_without_a_new_feature_is_refused() {
    let mut report = sample();
    report.teams[0].summary.new_feature.as_mut().unwrap().merged = 0;
    assert!(report
        .check(&acme(), 14)
        .unwrap_err()
        .contains("no new feature"));
}

#[test]
fn pull_requests_without_a_team_are_checked_by_team_and_in_the_orgs_part() {
    let acme = acme();
    assert_eq!(sample().check(&acme, 14), Ok(()), "the sample has them");
    let refused = |edit: &dyn Fn(&mut Evaluation)| {
        let mut report = sample();
        edit(&mut report);
        report.check(&acme, 14).unwrap_err()
    };
    assert!(refused(&|r| r.teams[0].without_team[0].repo = "app".into()).contains("owner/name"));
    for bad in DOT_NAMES {
        assert!(
            refused(&|r| r.teams[0].without_team[0].repo = bad.into()).contains("owner/name"),
            "a team's list: {bad}"
        );
        assert!(
            refused(&|r| r.without_team.as_mut().unwrap().by_repository[0].repo = bad.into())
                .contains("owner/name"),
            "the org's part: {bad}"
        );
    }
    assert!(refused(&|r| r.teams[0].without_team.reverse()).contains("out of order"));
    assert!(refused(&|r| {
        r.teams[0].without_team[0].merged = MergedCounts::default();
    })
    .contains("has none"));
    // The org's part: left out while a team lists some, not the first team's list, or adding up wrong.
    assert!(refused(&|r| r.without_team = None).contains("left out"));
    assert!(
        refused(&|r| r.without_team.as_mut().unwrap().by_repository[0].merged.fix += 1)
            .contains("not the first team's")
    );
    assert!(
        refused(&|r| r.without_team.as_mut().unwrap().merged.chore += 1).contains("do not add up")
    );
    assert!(refused(&|r| r.without_team.as_mut().unwrap().reverts += 1).contains("do not add up"));
    // A repository's name ignores case: two spellings in one list are one repository twice, and in the teams'
    // lists one repository that the org's part has once, as the first team writes it.
    assert!(refused(&|r| {
        let again = WithoutTeamRepository {
            repo: "ACME/app".into(),
            ..r.teams[0].without_team[0].clone()
        };
        r.teams[0].without_team.insert(1, again);
    })
    .contains("out of order or twice"));
    // Order is by the name as it reads without regard to case: `acme/Zoo` is after `acme/app`.
    assert!(refused(&|r| {
        let list = &mut r.teams[0].without_team;
        list[0].repo = "acme/Zoo".into();
        list[1].repo = "acme/app".into();
    })
    .contains("out of order or twice"));
    let mut report = sample();
    report.teams[1].without_team = vec![WithoutTeamRepository {
        repo: "ACME/APP".into(),
        merged: MergedCounts {
            fix: 7,
            ..MergedCounts::default()
        },
        reverts: 0,
    }];
    assert_eq!(
        report.check(&acme, 14),
        Ok(()),
        "the same repository, spelled another way, is not counted again"
    );
    // A second team that lists a repository the first lists differently does not change the org's part,
    // which is the first team's.
    let mut report = sample();
    report.teams[1].without_team = vec![WithoutTeamRepository {
        repo: "acme/app".into(),
        merged: MergedCounts {
            fix: 9,
            ..MergedCounts::default()
        },
        reverts: 0,
    }];
    assert_eq!(report.check(&acme, 14), Ok(()));
}

#[test]
fn more_new_features_than_pull_requests_merged_is_refused() {
    let acme = acme();
    let mut report = sample();
    let summary = &mut report.teams[0].summary;
    let typed = summary.merged.feat
        + summary.merged.fix
        + summary.merged.refactor
        + summary.merged.docs
        + summary.merged.test
        + summary.merged.chore
        + summary.merged.other;
    summary.new_feature.as_mut().unwrap().merged = typed;
    assert_eq!(
        report.check(&acme, 14),
        Ok(()),
        "all of them may be features"
    );
    report.teams[0].summary.new_feature.as_mut().unwrap().merged = typed + 1;
    assert!(report
        .check(&acme, 14)
        .unwrap_err()
        .contains("more new features"));
}

#[test]
fn the_sample_survives_a_round_trip_and_leaves_out_what_has_no_value() {
    let again = serde_json::to_value(sample()).unwrap();
    assert_eq!(again, serde_json::from_str::<Value>(SAMPLE).unwrap());
    let quiet = &again["teams"][1]["summary"];
    assert!(
        quiet.get("prLeadMedianSeconds").is_none() && quiet.get("costPerMergedPrUsd").is_none()
    );
    assert!(
        !SAMPLE.contains("null"),
        "an optional field is left out, never null"
    );
}

#[test]
fn accepts_the_sample_and_refuses_reports_that_are_not_what_was_asked_for() {
    assert_eq!(sample().check(&acme(), 14), Ok(()));
    assert!(sample().check(&Id::parse("other").unwrap(), 14).is_err());
    assert!(sample().check(&acme(), 7).is_err());
    assert!(sample().check(&acme(), 91).is_err());
}

#[test]
fn a_team_in_another_time_zone_is_drawn_against_its_own_period() {
    let mut report = sample();
    report.teams[0].from = Date::parse("2026-11-12").unwrap();
    report.teams[0].until = Date::parse("2026-11-25").unwrap();
    report.teams[0].by_day[1].date = Date::parse("2026-11-25").unwrap();
    assert_eq!(
        report.check(&acme(), 14),
        Ok(()),
        "a day after the answering node's `until`"
    );
    report.teams[0].from = Date::parse("2026-11-11").unwrap();
    report.teams[0].until = Date::parse("2026-11-24").unwrap();
    let outside = report.check(&acme(), 14).unwrap_err();
    assert!(
        outside.contains("outside"),
        "but not outside its own period: {outside}"
    );
    let team = &mut report.teams[0];
    std::mem::swap(&mut team.from, &mut team.until);
    assert!(report
        .check(&acme(), 14)
        .unwrap_err()
        .contains("ends before"));
}

#[test]
fn a_team_without_participants_leaves_them_out_and_reads_them_back_when_there_are_some() {
    let value = serde_json::to_value(sample()).unwrap();
    let docs = &value["teams"][1];
    assert!(docs.get("participants").is_none() && docs.get("unattributedMerged").is_none());
    let app = &value["teams"][0];
    assert_eq!(app["participants"].as_array().unwrap().len(), 3);
    assert_eq!(app["unattributedMerged"], 1);
    assert!(app["participants"][2].get("costPerMergedPrUsd").is_none());
    // An answer of a node that does not know of participants still reads.
    let mut old = value.clone();
    old["teams"][0]
        .as_object_mut()
        .unwrap()
        .remove("participants");
    old["teams"][0]
        .as_object_mut()
        .unwrap()
        .remove("unattributedMerged");
    let read: Evaluation = serde_json::from_value(old).unwrap();
    assert_eq!(read.check(&acme(), 14), Ok(()));
    assert!(read.teams[0].participants.is_empty());
}

#[test]
fn a_team_with_two_repositories_breaks_its_numbers_down_and_a_team_with_one_does_not() {
    let value = serde_json::to_value(sample()).unwrap();
    let repos = value["teams"][0]["byRepository"].as_array().unwrap();
    assert_eq!(repos.len(), 2);
    assert!(repos[0]["summary"].get("costPerMergedPrUsd").is_none());
    assert!(value["teams"][1].get("byRepository").is_none());
    // An answer of a node that does not know of it still reads.
    let mut old = value.clone();
    old["teams"][0]
        .as_object_mut()
        .unwrap()
        .remove("byRepository");
    let read: Evaluation = serde_json::from_value(old).unwrap();
    assert_eq!(read.check(&acme(), 14), Ok(()));
    assert!(read.teams[0].by_repository.is_empty());
}

#[test]
fn refuses_repositories_that_are_not_well_formed_or_do_not_add_up_to_the_team() {
    let refused = |change: &dyn Fn(&mut TeamEvaluation)| {
        let mut report = sample();
        change(&mut report.teams[0]);
        report.check(&acme(), 14).unwrap_err()
    };
    assert!(refused(&|t| t.by_repository[0].summary.merged.feat += 1).contains("do not add up"));
    assert!(refused(&|t| t.by_repository[1].summary.reverts = 0).contains("do not add up"));
    assert!(refused(&|t| t.by_repository.reverse()).contains("out of order"));
    assert!(
        refused(&|t| t.by_repository[1].repo = "acme/app".into()).contains("out of order or twice")
    );
    for bad in ["acme", "acme/", "/web", "acme/we b", "acme/web/x", ""]
        .into_iter()
        .chain(DOT_NAMES)
    {
        let bad = bad.to_owned();
        assert!(
            refused(&|t| t.by_repository[1].repo = bad.clone()).contains("owner/name"),
            "{bad}"
        );
    }
    assert!(
        refused(&|t| t.by_repository[0].summary.cost_per_merged_pr_usd = Some(1.0))
            .contains("has none")
    );
    assert!(refused(&|t| t.by_repository[0].summary.main_red_seconds = 1799).contains("red time"));
    assert!(refused(&|t| t.by_repository[0].summary.main_red_seconds = 1801).contains("red time"));
    assert!(refused(&|t| t.summary.main_red_seconds = 3601).contains("red time"));
    assert!(refused(&|t| {
        let one = t.by_repository[0].clone();
        t.by_repository = (0..=MAX_REPOSITORIES)
            .map(|n| RepositoryEvaluation {
                repo: format!("acme/r{n:03}"),
                ..one.clone()
            })
            .collect();
    })
    .contains("more repositories"));
}

#[test]
fn refuses_participants_that_are_not_well_formed_or_do_not_add_up_to_the_summary() {
    let refused = |change: &dyn Fn(&mut TeamEvaluation)| {
        let mut report = sample();
        change(&mut report.teams[0]);
        report.check(&acme(), 14).unwrap_err()
    };
    assert!(refused(&|t| t.participants[0].merged += 1).contains("do not add up"));
    assert!(refused(&|t| t.unattributed_merged = 0).contains("do not add up"));
    assert!(refused(&|t| t.participants[1].name = "backend".into()).contains("twice"));
    assert!(refused(&|t| t.participants[0].name = String::new()).contains("usable name"));
    assert!(refused(&|t| t.participants[0].name = "x".repeat(201)).contains("usable name"));
    assert!(refused(&|t| t.participants[0].cost_usd = -0.01).contains("malformed cost"));
    let whole = 14 * 86_400;
    assert!(refused(&|t| {
        let p = &mut t.participants[0];
        (p.busy_seconds, p.waiting_seconds, p.idle_seconds) = (whole, 1, 0);
    })
    .contains("more time than the period"));
    assert!(
        refused(&|t| t.participants[0].idle_seconds = 1_000_000_000_000)
            .contains("more time than the period")
    );
    assert!(refused(&|t| t.participants[0].busy_seconds = u64::MAX).contains("more time"));
    let mut full = sample();
    let p = &mut full.teams[0].participants[0];
    (p.busy_seconds, p.waiting_seconds, p.idle_seconds) = (whole, 0, 0);
    assert_eq!(
        full.check(&acme(), 14),
        Ok(()),
        "alive the whole period is the most"
    );
    assert!(refused(&|t| t.participants[0].cost_usd = f64::NAN).contains("malformed cost"));
    assert!(
        refused(&|t| t.participants[0].cost_per_merged_pr_usd = Some(f64::INFINITY))
            .contains("malformed cost")
    );
    assert!(refused(&|t| {
        let one = t.participants[0].clone();
        t.participants = (0..1001)
            .map(|n| ParticipantEvaluation {
                name: n.to_string(),
                ..one.clone()
            })
            .collect();
    })
    .contains("more participants"));
    // Only unattributed pull requests, with no participant, still have to add up.
    assert!(refused(&|t| {
        t.participants.clear();
        t.unattributed_merged = 6;
    })
    .contains("do not add up"));
    let mut all = sample();
    all.teams[0].participants.clear();
    all.teams[0].unattributed_merged = 7;
    assert_eq!(all.check(&acme(), 14), Ok(()));
}

#[test]
fn refuses_a_malformed_report() {
    let refused = |change: &dyn Fn(&mut Evaluation)| {
        let mut report = sample();
        change(&mut report);
        report.check(&acme(), 14).unwrap_err()
    };
    assert!(refused(&|r| r.teams[0].by_day.reverse()).contains("out of order"));
    assert!(
        refused(&|r| r.teams[0].by_day[1].date = Date::parse("2026-12-01").unwrap())
            .contains("outside")
    );
    assert!(refused(&|r| r.teams[0].by_day[0].cost_usd = None).contains("some days"));
    assert!(refused(&|r| {
        r.teams[0].is_usage_known = false;
        for day in &mut r.teams[0].by_day {
            day.cost_usd = None;
        }
    })
    .contains("whose days have no cost"));
    assert!(refused(&|r| r.teams[0].by_day[0].cost_usd = Some(-1.0)).contains("malformed cost"));
    assert!(refused(&|r| r.teams[0].by_day[0].cost_usd = Some(f64::NAN)).contains("malformed cost"));
    assert!(
        refused(&|r| r.teams[0].summary.cost_per_merged_pr_usd = Some(f64::INFINITY))
            .contains("malformed cost")
    );
    assert!(refused(&|r| r.unavailable[0].team = Id::parse("app").unwrap()).contains("twice"));
    assert!(refused(&|r| std::mem::swap(&mut r.from, &mut r.until)).contains("ends before"));
}

#[test]
fn the_period_is_as_long_as_the_days_asked_for() {
    let mut report = sample();
    report.until = Date::parse("2030-01-01").unwrap();
    assert!(report
        .check(&acme(), 14)
        .unwrap_err()
        .contains("not 14 days long"));
    let mut report = sample();
    report.teams[0].from = Date::parse("2020-01-01").unwrap();
    assert!(report
        .check(&acme(), 14)
        .unwrap_err()
        .contains("not 14 days long"));
    assert_eq!(
        period_days(
            &Date::parse("2026-02-27").unwrap(),
            &Date::parse("2026-03-02").unwrap()
        ),
        Some(4)
    );
}

#[test]
fn the_samples_numbers_follow_the_rules() {
    let team = &sample().teams[0];
    let days = &team.by_day;
    let all = |pick: fn(&DayEvaluation) -> &Vec<u64>| -> Vec<u64> {
        days.iter().flat_map(|day| pick(day).clone()).collect()
    };
    let pr_leads = all(|day| &day.pr_lead_seconds);
    let issue_leads = all(|day| &day.issue_lead_seconds);
    let summary = &team.summary;
    assert_eq!(summary.pr_lead_median_seconds, median(&pr_leads));
    assert_eq!(summary.pr_lead_p90_seconds, p90(&pr_leads));
    assert_eq!(summary.issue_lead_median_seconds, median(&issue_leads));
    assert_eq!(summary.issue_lead_p90_seconds, p90(&issue_leads));
    let red: u64 = days.iter().map(|day| day.main_red_seconds).sum();
    assert_eq!(summary.main_red_seconds, red);
    let longest = summary.longest_red_seconds;
    assert!(
        longest <= red && (red == 0) == (longest == 0),
        "a span is part of the red time"
    );
    assert_eq!(
        summary.reverts,
        days.iter().map(|day| day.reverts).sum::<u32>()
    );
    let sum =
        |pick: fn(&MergedCounts) -> u32| days.iter().map(|day| pick(&day.merged)).sum::<u32>();
    let merged = &summary.merged;
    assert_eq!(
        [
            merged.feat,
            merged.fix,
            merged.refactor,
            merged.docs,
            merged.test,
            merged.chore,
            merged.other
        ],
        [
            sum(|m| m.feat),
            sum(|m| m.fix),
            sum(|m| m.refactor),
            sum(|m| m.docs),
            sum(|m| m.test),
            sum(|m| m.chore),
            sum(|m| m.other)
        ]
    );
    let total = merged.feat
        + merged.fix
        + merged.refactor
        + merged.docs
        + merged.test
        + merged.chore
        + merged.other
        + summary.reverts;
    assert_eq!(
        pr_leads.len() as u32,
        total,
        "one lead time for each pull request merged, reverts included"
    );
    let cost: f64 = days.iter().filter_map(|day| day.cost_usd).sum();
    let per_pr = summary.cost_per_merged_pr_usd.unwrap();
    assert!(
        (per_pr - cost / f64::from(total)).abs() < 0.005,
        "{per_pr} against {cost} over {total}"
    );
}

#[test]
fn the_median_and_the_p90_are_worked_out_as_the_spec_says() {
    assert_eq!((median(&[]), p90(&[])), (None, None));
    assert_eq!((median(&[7]), p90(&[7])), (Some(7), Some(7)));
    assert_eq!(
        median(&[9000, 21600]),
        Some(15300),
        "the mean of the two middle samples"
    );
    assert_eq!(median(&[3, 4]), Some(3), "rounded down");
    assert_eq!(
        median(&[u64::MAX, u64::MAX]),
        Some(u64::MAX),
        "without overflow"
    );
    let ten: Vec<u64> = (1..=10).collect();
    assert_eq!(p90(&ten), Some(9), "9 in 10 samples do not exceed it");
    let eleven: Vec<u64> = (1..=11).collect();
    assert_eq!(p90(&eleven), Some(10), "ceil(0.9 * 11) = 10");
    assert_eq!(p90(&[5, 1, 3]), Some(5));
}

#[test]
fn a_team_with_no_usage_known_has_no_cost_and_one_with_usage_has_every_cost() {
    let mut unknown = sample();
    unknown.teams[0].is_usage_known = false;
    unknown.teams[0].summary.cost_per_merged_pr_usd = None;
    for day in &mut unknown.teams[0].by_day {
        day.cost_usd = None;
    }
    assert_eq!(
        unknown.check(&acme(), 14),
        Ok(()),
        "a cost that is not known is left out"
    );
    let json = serde_json::to_value(&unknown).unwrap();
    assert!(json["teams"][0]["byDay"][0].get("costUsd").is_none());
    assert!(json["teams"][0]["summary"]
        .get("costPerMergedPrUsd")
        .is_none());
    let mut zero = sample();
    for day in &mut zero.teams[0].by_day {
        day.cost_usd = Some(0.0);
    }
    zero.teams[0].summary.cost_per_merged_pr_usd = Some(0.0);
    assert_eq!(zero.check(&acme(), 14), Ok(()), "a known cost of 0 is 0");
}

#[test]
fn a_team_says_whether_its_usage_is_known_and_the_days_agree() {
    let mut known = sample();
    known.teams[0].is_usage_known = true;
    for day in &mut known.teams[0].by_day {
        day.cost_usd = Some(1.0);
    }
    assert_eq!(known.check(&acme(), 14), Ok(()));
    let json = serde_json::to_value(&known).unwrap();
    assert_eq!(json["teams"][0]["usageKnown"], true);
    let back: Evaluation = serde_json::from_value(json).unwrap();
    assert!(back.teams[0].is_usage_known);

    let mut unknown = known.clone();
    unknown.teams[0].is_usage_known = false;
    for day in &mut unknown.teams[0].by_day {
        day.cost_usd = None;
    }
    unknown.teams[0].summary.cost_per_merged_pr_usd = None;
    assert_eq!(unknown.check(&acme(), 14), Ok(()));
    let json = serde_json::to_value(&unknown).unwrap();
    assert!(
        json["teams"][0].get("usageKnown").is_none(),
        "left out, not false"
    );
    let back: Evaluation = serde_json::from_value(json).unwrap();
    assert!(
        !back.teams[0].is_usage_known,
        "an answer of an earlier release has none"
    );

    let mut some_missing = known.clone();
    some_missing.teams[0].by_day[0].cost_usd = None;
    assert!(
        some_missing.check(&acme(), 14).is_err(),
        "a cost on some days and not on the others"
    );

    // No day has a cost, the summary has none: only the team's word says it is known, and the days do not agree.
    let mut disagrees = known;
    for day in &mut disagrees.teams[0].by_day {
        day.cost_usd = None;
    }
    disagrees.teams[0].summary.cost_per_merged_pr_usd = None;
    assert!(
        disagrees.check(&acme(), 14).is_err(),
        "a team that says its usage is known has a cost on every day"
    );
}
