//! What the copy keeps: 7 days, and of those a cap per team, so that a busy team pushes out only its own copies. What the
//! cap drops before its 7 days is counted, by team and day, so the root's read says that its week is short.
use super::{CopiedMessage, DroppedCopies, COPIES_PER_TEAM, COPY_DAYS};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Id;
use std::collections::BTreeMap;

/// What a pass keeps, and what the cap dropped before its 7 days.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pruned {
    pub kept: Vec<CopiedMessage>,
    pub dropped: Vec<CopiedMessage>,
}

/// What is still kept at `now`: the copies of the last 7 days, and of those, the newest 1000 that each team's agents
/// wrote and the newest 1000 that each team's agents took here. A copy is kept while either of its counts allows it.
pub(super) fn pruned(copies: Vec<CopiedMessage>, now: OffsetDateTime) -> Pruned {
    let mut written: BTreeMap<Id, usize> = BTreeMap::new();
    let mut taken: BTreeMap<Id, usize> = BTreeMap::new();
    let (mut kept, mut dropped): (Vec<CopiedMessage>, Vec<CopiedMessage>) = copies
        .into_iter()
        .rev()
        .filter(|copy| is_this_week(&copy.message.at, now))
        .partition(|copy| {
            let is_written_kept = counted(&mut written, &copy.message.from_team) <= COPIES_PER_TEAM;
            let is_taken_kept = copy.taken_at.is_some()
                && counted(&mut taken, &copy.message.team) <= COPIES_PER_TEAM;
            is_written_kept || is_taken_kept
        });
    kept.reverse();
    dropped.reverse();
    Pruned { kept, dropped }
}

fn is_this_week(at: &str, now: OffsetDateTime) -> bool {
    clock::parse(at).is_some_and(|at| now - at <= Duration::days(COPY_DAYS))
}

/// Counts one more for `team`, and gives its count so far.
fn counted(counts: &mut BTreeMap<Id, usize>, team: &Id) -> usize {
    let count = counts.entry(team.clone()).or_default();
    *count += 1;
    *count
}

/// The day of `at`, as `YYYY-MM-DD` in UTC.
fn day_of(at: OffsetDateTime) -> String {
    clock::format(at).chars().take(10).collect()
}

/// The tally of what the cap dropped, with `dropped` added on `now`'s day: each copy counts for the team that wrote it
/// and, when it was taken here, for the team that took it. Days older than 7 are forgotten.
pub(super) fn tallied(
    tally: Vec<DroppedCopies>,
    dropped: &[CopiedMessage],
    now: OffsetDateTime,
) -> Vec<DroppedCopies> {
    let today = day_of(now);
    let first_day = day_of(now - Duration::days(COPY_DAYS));
    let mut counts: BTreeMap<(String, Id), u64> = tally
        .into_iter()
        .filter(|one| one.day >= first_day)
        .map(|one| ((one.day, one.team), one.count))
        .collect();
    for copy in dropped {
        let teams = [
            Some(&copy.message.from_team),
            copy.taken_at
                .as_ref()
                .map(|_| &copy.message.team)
                .filter(|team| *team != &copy.message.from_team),
        ];
        for team in teams.into_iter().flatten() {
            *counts.entry((today.clone(), team.clone())).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(|((day, team), count)| DroppedCopies { team, day, count })
        .collect()
}

/// How many of `team`'s copies the cap dropped in the last 7 days.
pub(super) fn dropped_early(tally: &[DroppedCopies], team: &Id, now: OffsetDateTime) -> u64 {
    let first_day = day_of(now - Duration::days(COPY_DAYS));
    tally
        .iter()
        .filter(|one| &one.team == team && one.day >= first_day)
        .map(|one| one.count)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::agent_message::MessageFromAgent;
    use agency_proto::EnvelopeId;

    fn written_at(n: u8, at: &str) -> CopiedMessage {
        CopiedMessage {
            via: None,
            message: MessageFromAgent {
                id: EnvelopeId::from_bytes([n; 16]),
                org: Id::parse("acme").unwrap(),
                team: Id::parse("app").unwrap(),
                to: "author".into(),
                from_team: Id::parse("web").unwrap(),
                from: "reviewer".into(),
                text: "hi".into(),
                in_reply_to: None,
                at: at.into(),
            },
            taken_at: None,
        }
    }

    fn now() -> OffsetDateTime {
        clock::parse("2026-12-08T12:00:00Z").unwrap()
    }

    #[test]
    fn a_copy_is_kept_seven_days_from_its_time_and_one_older_is_not_dropped_early() {
        let Pruned { kept, dropped } = pruned(
            vec![
                written_at(1, "2026-12-01T11:59:59Z"),
                written_at(2, "2026-12-01T12:00:00Z"),
                written_at(3, "2026-12-08T11:00:00Z"),
            ],
            now(),
        );
        let ids: Vec<EnvelopeId> = kept.into_iter().map(|copy| copy.message.id).collect();
        assert_eq!(
            ids,
            [
                EnvelopeId::from_bytes([2; 16]),
                EnvelopeId::from_bytes([3; 16])
            ]
        );
        assert_eq!(dropped, []);
    }

    #[test]
    fn past_a_thousand_of_a_team_its_oldest_go_first_and_no_other_teams() {
        let of_ops = CopiedMessage {
            via: None,
            message: MessageFromAgent {
                from_team: Id::parse("ops").unwrap(),
                ..written_at(250, "2026-12-08T10:00:00Z").message
            },
            taken_at: None,
        };
        let of_web: Vec<CopiedMessage> = (0..=COPIES_PER_TEAM)
            .map(|n| written_at((n % 250) as u8, "2026-12-08T11:00:00Z"))
            .collect();
        let Pruned { kept, dropped } =
            pruned([vec![of_ops.clone()], of_web.clone()].concat(), now());
        assert_eq!(kept.len(), COPIES_PER_TEAM + 1);
        assert_eq!(kept[0], of_ops, "ops' copy is not web's to push out");
        assert_eq!(kept[1], of_web[1], "web's oldest went");
        assert_eq!(dropped, [of_web[0].clone()]);
    }

    #[test]
    fn a_copy_taken_here_is_kept_by_the_count_of_the_team_that_took_it() {
        let taken_from_web = CopiedMessage {
            taken_at: Some("2026-12-08T10:00:01Z".into()),
            ..written_at(250, "2026-12-08T10:00:00Z")
        };
        let written_by_web: Vec<CopiedMessage> = (0..COPIES_PER_TEAM)
            .map(|n| written_at((n % 250) as u8, "2026-12-08T11:00:00Z"))
            .collect();
        let both = [vec![taken_from_web.clone()], written_by_web.clone()].concat();
        let Pruned { kept, .. } = pruned(both, now());
        assert_eq!(kept.len(), COPIES_PER_TEAM + 1);
        assert_eq!(kept[0], taken_from_web, "app took it, under app's count");
        let untaken = CopiedMessage {
            taken_at: None,
            ..taken_from_web
        };
        let Pruned { kept, .. } = pruned([vec![untaken], written_by_web.clone()].concat(), now());
        assert_eq!(
            kept, written_by_web,
            "not taken here: only web's count holds it"
        );
    }

    fn dropped_on(team: &str, day: &str, count: u64) -> DroppedCopies {
        DroppedCopies {
            team: Id::parse(team).unwrap(),
            day: day.into(),
            count,
        }
    }

    #[test]
    fn a_dropped_copy_counts_for_the_team_that_wrote_it_and_the_one_that_took_it() {
        let taken = CopiedMessage {
            taken_at: Some("2026-12-08T10:00:01Z".into()),
            ..written_at(1, "2026-12-08T10:00:00Z")
        };
        let tally = tallied(
            vec![dropped_on("web", "2026-12-08", 2)],
            &[taken, written_at(2, "2026-12-08T10:00:00Z")],
            now(),
        );
        assert_eq!(
            tally,
            [
                dropped_on("app", "2026-12-08", 1),
                dropped_on("web", "2026-12-08", 4)
            ]
        );
        assert_eq!(dropped_early(&tally, &Id::parse("web").unwrap(), now()), 4);
        assert_eq!(dropped_early(&tally, &Id::parse("app").unwrap(), now()), 1);
        assert_eq!(dropped_early(&tally, &Id::parse("ops").unwrap(), now()), 0);
    }

    #[test]
    fn what_was_dropped_more_than_seven_days_ago_is_forgotten() {
        let tally = vec![
            dropped_on("web", "2026-11-30", 5),
            dropped_on("web", "2026-12-01", 3),
        ];
        let web = Id::parse("web").unwrap();
        assert_eq!(dropped_early(&tally, &web, now()), 3);
        assert_eq!(
            tallied(tally, &[], now()),
            [dropped_on("web", "2026-12-01", 3)]
        );
    }
}
