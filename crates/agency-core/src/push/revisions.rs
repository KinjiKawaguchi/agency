use super::{Candidate, NoticeKind};

pub(crate) const CHANGED_MARKER: &str = "baseline/changed-request";

/// On upgrade, record revisions that already wait. Subsequent revisions can be told.
pub(crate) fn record_changed_baseline(requests: &[Candidate], notified: &mut Vec<String>) {
    if notified.iter().any(|key| key == CHANGED_MARKER) {
        return;
    }
    for request in requests.iter().filter(|one| is_revision(one)) {
        if !notified.contains(&request.key) {
            notified.push(request.key.clone());
        }
    }
    notified.push(CHANGED_MARKER.to_owned());
}

fn is_revision(one: &Candidate) -> bool {
    let NoticeKind::Request {
        org, team, request, ..
    } = &one.notice.kind
    else {
        return false;
    };
    one.key
        .starts_with(&format!("{org}/{team}/{request}@changed-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notice::Notice;
    use agency_proto::Id;

    #[test]
    fn an_upgrade_records_existing_revisions_and_tells_later_ones() {
        let candidate = |suffix: &str| Candidate {
            key: format!("acme/app/r-1{suffix}"),
            notice: Notice {
                kind: NoticeKind::Request {
                    org: Id::parse("acme").unwrap(),
                    team: Id::parse("app").unwrap(),
                    request: "r-1".into(),
                    team_label: None,
                    title: None,
                },
                badge: 1,
            },
        };
        let mut notified = vec!["acme/app/r-1".to_owned(), candidate("@changed-kept").key];
        record_changed_baseline(
            &[
                candidate("@changed-kept"),
                candidate("@changed-first"),
                candidate("@2026-11-24T13:00:00Z"),
            ],
            &mut notified,
        );
        record_changed_baseline(&[candidate("@changed-next")], &mut notified);
        assert_eq!(
            notified,
            [
                "acme/app/r-1",
                "acme/app/r-1@changed-kept",
                "acme/app/r-1@changed-first",
                CHANGED_MARKER,
            ]
        );
    }
}
