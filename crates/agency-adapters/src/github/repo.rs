//! What GitHub says of a repository besides its pull requests, for a review of progress: the issues closed, the
//! requests of the owner that are open, the releases published, and how far the default branch is ahead of a tag.
//! It reads through the machine's own `gh`, as the rest of this module does, and `gh api --jq` makes the lines.
use super::gh::{Gh, GhError};
use super::runs::default_branch;
use super::Repo;
use agency_core::ports::{Behind, ClosedIssue, OpenRequest, ReleaseCut, RepoFacts};
use agency_proto::clock::{self, OffsetDateTime};

/// A tag as it goes into a request path: what a release tag is made of, and nothing else.
fn is_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 100
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// The issues closed since `since`, in the lines `closed_at<TAB>label<TAB>label…`. A line that is not one is left out.
/// `since` filters on the last update on GitHub's side, so the closing time is checked here.
fn read_closed(text: &str, since: OffsetDateTime, label: &str) -> Vec<ClosedIssue> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let closed_at = clock::parse(fields.next()?)?;
            (closed_at >= since).then(|| ClosedIssue {
                closed_at,
                is_request: fields.any(|name| name.eq_ignore_ascii_case(label)),
            })
        })
        .collect()
}

/// The open issues in the lines `number<TAB>created_at`.
fn read_open(text: &str) -> Vec<OpenRequest> {
    text.lines()
        .filter_map(|line| {
            let (number, opened) = line.split_once('\t')?;
            Some(OpenRequest {
                number: number.parse().ok()?,
                opened_at: clock::parse(opened)?,
            })
        })
        .collect()
}

/// The releases in the lines `tag<TAB>published_at`, published since `since`.
fn read_releases(text: &str, since: OffsetDateTime) -> Vec<ReleaseCut> {
    text.lines()
        .filter_map(|line| {
            let (tag, published) = line.split_once('\t')?;
            let published_at = clock::parse(published)?;
            (published_at >= since && !tag.is_empty()).then(|| ReleaseCut {
                tag: tag.to_owned(),
                published_at,
            })
        })
        .collect()
}

fn issues_args(
    repo: &Repo<'_>,
    state: &str,
    label: Option<&str>,
    since: Option<OffsetDateTime>,
    jq: &str,
) -> Vec<String> {
    let mut rest: Vec<String> = [
        &format!("repos/{}/issues", repo.full_name()),
        "--method",
        "GET",
        "-f",
        &format!("state={state}"),
        "-f",
        "per_page=100",
    ]
    .map(String::from)
    .to_vec();
    if let Some(label) = label {
        rest.extend(["-f".into(), format!("labels={label}")]);
    }
    if let Some(since) = since {
        rest.extend(["-f".into(), format!("since={}", clock::format(since))]);
    }
    // A pull request is an issue to GitHub's list; it is not one here.
    rest.extend(["--paginate".into(), "--jq".into(), jq.into()]);
    repo.api(rest)
}

/// What GitHub says of `repo` since `since`, with `label` the label of the owner's requests.
pub async fn repo_facts(
    gh: &dyn Gh,
    repo: &Repo<'_>,
    since: OffsetDateTime,
    label: &str,
) -> Result<RepoFacts, GhError> {
    let closed = issues_args(
        repo,
        "closed",
        None,
        Some(since),
        ".[] | select(.pull_request == null) | [.closed_at] + [.labels[].name] | @tsv",
    );
    let open = issues_args(
        repo,
        "open",
        Some(label),
        None,
        ".[] | select(.pull_request == null) | [.number, .created_at] | @tsv",
    );
    let releases = repo.api(
        [
            &format!("repos/{}/releases", repo.full_name()),
            "--method",
            "GET",
            "-f",
            "per_page=100",
            "--paginate",
            "--jq",
            ".[] | select(.draft | not) | [.tag_name, .published_at] | @tsv",
        ]
        .map(String::from)
        .to_vec(),
    );
    Ok(RepoFacts {
        closed_issues: read_closed(&gh.run(&closed).await?, since, label),
        open_requests: read_open(&gh.run(&open).await?),
        releases: read_releases(&gh.run(&releases).await?, since),
    })
}

/// How far the default branch of `repo` is ahead of `tag`: the commits, and how many of them begin with `feat`.
pub async fn behind(gh: &dyn Gh, repo: &Repo<'_>, tag: &str) -> Result<Behind, GhError> {
    if !is_tag(tag) {
        return Err(GhError::Failed);
    }
    let branch = default_branch(gh, repo).await?;
    let args = repo.api(
        [
            &format!("repos/{}/compare/{tag}...{branch}", repo.full_name()),
            "--jq",
            "[.ahead_by, (.commits | length), ([.commits[].commit.message | split(\"\\n\")[0] | select(test(\"^feat[(!:]\"))] | length)] | @tsv",
        ]
        .map(String::from)
        .to_vec(),
    );
    read_behind(&gh.run(&args).await?).ok_or(GhError::Failed)
}

/// `ahead_by<TAB>listed<TAB>feat`. GitHub lists at most 250 commits of a comparison: with fewer listed than ahead,
/// the feature count is not known.
fn read_behind(text: &str) -> Option<Behind> {
    let mut fields = text.trim().split('\t');
    let ahead: u32 = fields.next()?.parse().ok()?;
    let listed: u32 = fields.next()?.parse().ok()?;
    let feat: u32 = fields.next()?.parse().ok()?;
    Some(Behind {
        commits: ahead,
        feat_commits: (listed == ahead).then_some(feat),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> OffsetDateTime {
        clock::parse(text).unwrap()
    }

    #[test]
    fn closed_issues_count_from_the_start_and_tell_the_owners_requests() {
        let text = "2026-11-24T10:00:00Z\tbug\towner-request\n2026-11-17T00:00:00Z\n2026-11-16T23:59:59Z\towner-request\nbroken\n\tbug\n2026-11-20T09:00:00Z\n2026-11-21T09:00:00Z\tnot-owner-request\towner-requests\n2026-11-22T09:00:00Z\tOwner-Request\n";
        let found = read_closed(text, at("2026-11-17T00:00:00Z"), "owner-request");
        let summary: Vec<(&str, bool)> = found
            .iter()
            .map(|one| {
                (
                    if one.is_request { "request" } else { "plain" },
                    one.is_request,
                )
            })
            .collect();
        assert_eq!(
            found.len(),
            5,
            "the one before the start and the broken ones are left out"
        );
        assert_eq!(
            summary.iter().filter(|(_, request)| *request).count(),
            2,
            "a label that only holds the name is another label; one that differs in case is the same, as GitHub's own filter has it"
        );
        assert_eq!(
            found[1].closed_at,
            at("2026-11-17T00:00:00Z"),
            "at the start counts"
        );
    }

    #[test]
    fn open_requests_and_releases_are_read_from_their_lines() {
        let open =
            read_open("12\t2026-11-10T08:00:00Z\nx\t2026-11-10T08:00:00Z\n13\tnot a time\n14\n");
        assert_eq!(open.len(), 1);
        assert_eq!(
            (open[0].number, open[0].opened_at),
            (12, at("2026-11-10T08:00:00Z"))
        );
        let cut = read_releases(
            "v0.7.0\t2026-11-30T12:09:16Z\nv0.6.0\t2026-11-10T00:00:00Z\n\t2026-11-30T00:00:00Z\nv0.8.0\tnot a time\n",
            at("2026-11-24T00:00:00Z"),
        );
        let tags: Vec<&str> = cut.iter().map(|one| one.tag.as_str()).collect();
        assert_eq!(tags, ["v0.7.0"]);
    }

    #[test]
    fn behind_counts_the_commits_and_the_features_when_all_were_listed() {
        assert_eq!(
            read_behind("7\t7\t3\n"),
            Some(Behind {
                commits: 7,
                feat_commits: Some(3)
            })
        );
        assert_eq!(
            read_behind("300\t250\t40\n"),
            Some(Behind {
                commits: 300,
                feat_commits: None
            }),
            "GitHub listed 250 of 300"
        );
        assert_eq!(read_behind("nope"), None);
        assert_eq!(read_behind("1\t1\n"), None);
    }

    #[test]
    fn a_tag_is_what_a_release_tag_is_made_of() {
        for good in ["v0.7.0", "apple-v0.3.2", "v1.0.0+build.5", "r_1"] {
            assert!(is_tag(good), "{good}");
        }
        for bad in [
            "",
            "a/b",
            "v1 0",
            "v1..2/../x",
            "a?b",
            "a\nb",
            &"v".repeat(101),
        ] {
            assert!(!is_tag(bad), "{bad:?}");
        }
    }
}
