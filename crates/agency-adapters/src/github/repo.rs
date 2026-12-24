//! What GitHub says of a repository besides its pull requests, for a review of progress: the issues closed, the
//! requests of the owner that are open, the releases published, and how far the default branch is ahead of a tag.
//! It reads through the machine's own `gh`, as the rest of this module does, and `gh api --jq` makes the lines.
//! The issues closed are counted by the search API (`total_count`, two requests with the label of the owner's requests
//! and without it) and not listed: the issues of a busy repository, with the pull requests that GitHub lists among
//! them and those updated since, are thousands of lines over tens of pages, and the search has a rate limit of its
//! own, apart from the one the rest of the machine's reads spend.
use super::gh::{Gh, GhError};
use super::runs::default_branch;
use super::Repo;
use agency_core::ports::{Behind, OpenIssues, OpenRequest, ReleaseCut, RepoFacts};
use agency_proto::client_version::is_version;
use agency_proto::clock::{self, OffsetDateTime};
use std::collections::BTreeMap;

/// A tag as it goes into a request path: what a release tag is made of, and nothing else.
fn is_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 100
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// A label as it goes into a search query, in quotes: what a label is made of, and nothing that ends the quotes or
/// starts another part of the query.
fn is_label(label: &str) -> bool {
    !label.is_empty()
        && label.chars().count() <= 100
        && label
            .chars()
            .all(|c| !c.is_control() && !matches!(c, '"' | '\\'))
}

/// The arguments of a search for the issues of `repo` closed since `since` (with `label`, when given), answering their
/// number.
fn count_closed_args(repo: &Repo<'_>, since: OffsetDateTime, label: Option<&str>) -> Vec<String> {
    let mut query = format!(
        "repo:{} is:issue is:closed closed:>={}",
        repo.full_name(),
        clock::format(since)
    );
    if let Some(label) = label {
        query.push_str(&format!(" label:\"{label}\""));
    }
    count_args(repo, &query)
}

/// The arguments of a search for the open issues of `repos`, all on the host of `first` (opened before
/// `opened_before`, when given), answering their number: one search, however many they are.
fn count_open_args(
    first: &Repo<'_>,
    repos: &[Repo<'_>],
    opened_before: Option<OffsetDateTime>,
) -> Vec<String> {
    let named: Vec<String> = repos
        .iter()
        .map(|repo| format!("repo:{}", repo.full_name()))
        .collect();
    let mut query = format!("{} is:issue is:open", named.join(" "));
    if let Some(before) = opened_before {
        query.push_str(&format!(" created:<{}", clock::format(before)));
    }
    count_args(first, &query)
}

/// A search of the issues that answers how many `query` finds. A search that GitHub says is incomplete is an
/// error, never a number that is too low.
fn count_args(repo: &Repo<'_>, query: &str) -> Vec<String> {
    repo.api(
        [
            "search/issues",
            "--method",
            "GET",
            "-f",
            &format!("q={query}"),
            "-f",
            "per_page=1",
            "--jq",
            "if .incomplete_results then error(\"incomplete\") else .total_count end",
        ]
        .map(String::from)
        .to_vec(),
    )
}

/// A count in the one line the search gave.
fn read_count(text: &str) -> Option<u32> {
    text.trim().parse().ok()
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

/// The arguments of the read of the open issues that carry `label`.
fn open_requests_args(repo: &Repo<'_>, label: &str) -> Vec<String> {
    repo.api(
        [
            &format!("repos/{}/issues", repo.full_name()),
            "--method",
            "GET",
            "-f",
            "state=open",
            "-f",
            "per_page=100",
            "-f",
            &format!("labels={label}"),
            "--paginate",
            "--jq",
            // A pull request is an issue to GitHub's list; it is not one here.
            ".[] | select(.pull_request == null) | [.number, .created_at] | @tsv",
        ]
        .map(String::from)
        .to_vec(),
    )
}

/// What GitHub says of `repo` since `since`, with `label` the label of the owner's requests.
pub async fn repo_facts(
    gh: &dyn Gh,
    repo: &Repo<'_>,
    since: OffsetDateTime,
    label: &str,
) -> Result<RepoFacts, GhError> {
    if !is_label(label) {
        return Err(GhError::Failed);
    }
    let closed = count_closed_args(repo, since, None);
    let requests = count_closed_args(repo, since, Some(label));
    let open = open_requests_args(repo, label);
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
    // The four reads go together: each is a process of its own, and they do not wait on one another.
    let (closed, requests, open, releases) = tokio::try_join!(
        gh.run(&closed),
        gh.run(&requests),
        gh.run(&open),
        gh.run(&releases)
    )?;
    Ok(RepoFacts {
        issues_closed: read_count(&closed).ok_or(GhError::Failed)?,
        requests_closed: read_count(&requests).ok_or(GhError::Failed)?,
        open_requests: read_open(&open),
        releases: read_releases(&releases, since),
    })
}

/// The repository Agency itself is released from.
const AGENCY: Repo<'static> = Repo {
    host: None,
    owner: "KinjiKawaguchi",
    name: "agency",
};

/// When GitHub published each of the latest releases of Agency's nodes (a tag `vMAJOR.MINOR.PATCH`; the apps' releases
/// have tags of other forms), by release.
pub async fn releases_published(gh: &dyn Gh) -> Result<BTreeMap<String, OffsetDateTime>, GhError> {
    let path = format!("repos/{}/releases?per_page=100", AGENCY.full_name());
    let jq = ".[] | select(.draft | not) | [.tag_name, .published_at] | @tsv";
    let args = AGENCY.api([path.as_str(), "--jq", jq].map(String::from).to_vec());
    let listed = read_releases(&gh.run(&args).await?, OffsetDateTime::UNIX_EPOCH);
    let of_node = |one: ReleaseCut| {
        let release = one.tag.strip_prefix('v')?.to_owned();
        is_version(&release).then_some((release, one.published_at))
    };
    Ok(listed.into_iter().filter_map(of_node).collect())
}

/// The most repositories asked about at once, before their open issues are counted.
const LOOKS_AT_ONCE: usize = 5;

/// Fails unless the login is shown `repo` under that name. It is asked of the repository itself, which spends none
/// of the searches GitHub allows.
async fn is_there(gh: &dyn Gh, repo: &Repo<'_>) -> Result<(), GhError> {
    let path = format!("repos/{}", repo.full_name());
    let args = repo.api(
        [path.as_str(), "--jq", ".full_name"]
            .map(String::from)
            .to_vec(),
    );
    let named = gh.run(&args).await?;
    let is_it = named.trim().eq_ignore_ascii_case(&repo.full_name());
    is_it.then_some(()).ok_or(GhError::Failed)
}

/// Fails unless the login reads the issues of `repo`: it may see a repository and not its issues (a fine-grained
/// token grants the two apart). One item of them is asked of the repository, which spends no search either.
async fn reads_issues(gh: &dyn Gh, repo: &Repo<'_>) -> Result<(), GhError> {
    let path = format!("repos/{}/issues?per_page=1", repo.full_name());
    let args = repo.api([path.as_str(), "--jq", "length"].map(String::from).to_vec());
    gh.run(&args).await.map(drop)
}

/// What is asked of a repository before the search that counts it.
async fn look_at(gh: &dyn Gh, repo: &Repo<'_>, is_one_of_several: bool) -> Result<(), GhError> {
    // A search of one repository that is not there is refused by GitHub itself.
    if is_one_of_several {
        is_there(gh, repo).await?;
    }
    reads_issues(gh, repo).await
}

/// The open issues of `repos`, which are on one host, and those of them opened before `opened_before`. A search
/// leaves out a repository whose issues it may not show and answers for the rest, so each is asked about first:
/// a count is never too low in silence.
pub async fn open_issues(
    gh: &dyn Gh,
    repos: &[Repo<'_>],
    opened_before: OffsetDateTime,
) -> Result<OpenIssues, GhError> {
    // A search that names no repository would count the issues of all of GitHub.
    let first = repos.first().ok_or(GhError::Failed)?;
    let is_one_of_several = repos.len() > 1;
    for some in repos.chunks(LOOKS_AT_ONCE) {
        let looks = some.iter().map(|repo| look_at(gh, repo, is_one_of_several));
        futures_util::future::try_join_all(looks).await?;
    }
    let all = count_open_args(first, repos, None);
    let older = count_open_args(first, repos, Some(opened_before));
    let (all, older) = tokio::try_join!(gh.run(&all), gh.run(&older))?;
    Ok(OpenIssues {
        open: read_count(&all).ok_or(GhError::Failed)?,
        older: read_count(&older).ok_or(GhError::Failed)?,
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
    fn the_closed_issues_are_counted_by_a_search_that_says_what_it_asks() {
        let repo = Repo {
            host: None,
            owner: "acme",
            name: "app",
        };
        let since = at("2026-11-17T00:00:00Z");
        let all = count_closed_args(&repo, since, None).join(" ");
        assert!(
            all.contains("search/issues")
                && all.contains("q=repo:acme/app is:issue is:closed closed:>=2026-11-17T00:00:00Z")
                && !all.contains("label:"),
            "{all}"
        );
        let requests = count_closed_args(&repo, since, Some("owner-request")).join(" ");
        assert!(requests.contains(" label:\"owner-request\""), "{requests}");
        assert!(
            all.contains("incomplete_results"),
            "an incomplete search is an error, not a low count"
        );
        assert_eq!(read_count("313\n"), Some(313));
        assert_eq!(read_count("none"), None);
        assert_eq!(read_count(""), None);
    }

    #[test]
    fn the_open_issues_are_counted_by_a_search_of_issues_alone() {
        let repo = Repo {
            host: None,
            owner: "acme",
            name: "app",
        };
        let all = count_open_args(&repo, std::slice::from_ref(&repo), None).join(" ");
        assert!(
            all.contains("q=repo:acme/app is:issue is:open") && !all.contains("created:"),
            "{all}"
        );
        let older = count_open_args(
            &repo,
            std::slice::from_ref(&repo),
            Some(at("2026-11-10T00:00:00Z")),
        )
        .join(" ");
        assert!(
            older.contains("is:issue is:open created:<2026-11-10T00:00:00Z"),
            "{older}"
        );
        assert!(older.contains("incomplete_results"));
    }

    #[test]
    fn a_label_that_could_end_the_quotes_of_the_search_is_refused() {
        for good in ["owner-request", "Owner Request", "bug: p1", "日本語"] {
            assert!(is_label(good), "{good}");
        }
        for bad in [
            "",
            "a\"b",
            "a\\b",
            "x\"+repo:other/repo",
            "a\nb",
            &"l".repeat(101),
        ] {
            assert!(!is_label(bad), "{bad:?}");
        }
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
