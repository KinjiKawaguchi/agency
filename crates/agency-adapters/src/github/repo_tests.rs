//! `GithubDelivery`'s reads of a repository's issues, releases and distance from a tag, against a `gh` that answers
//! by what it is asked and notes the arguments.
use super::*;
use agency_core::config::DeliverySite;
use agency_proto::clock;
use std::sync::Mutex;

struct Scripted {
    calls: Mutex<Vec<String>>,
    fail_with: Option<GhError>,
}

impl Scripted {
    fn new() -> Self {
        Self {
            calls: Mutex::new(vec![]),
            fail_with: None,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl Gh for Scripted {
    async fn run(&self, args: &[String]) -> Result<String, GhError> {
        let joined = args.join(" ");
        self.calls.lock().unwrap().push(joined.clone());
        if let Some(error) = self.fail_with {
            return Err(error);
        }
        let answer = if joined.contains("state=closed") {
            "2026-11-24T10:00:00Z\towner-request\tbug\n2026-11-23T10:00:00Z\n"
        } else if joined.contains("state=open") {
            "21\t2026-11-10T08:00:00Z\n22\t2026-11-12T08:00:00Z\n"
        } else if joined.contains("/releases") {
            "v0.7.0\t2026-11-30T12:09:16Z\n"
        } else if joined.contains("--jq .default_branch") {
            "main\n"
        } else if joined.contains("/compare/") {
            "5\t5\t2\n"
        } else {
            ""
        };
        Ok(answer.to_owned())
    }
}

fn site(repo: &str, host: Option<&str>) -> DeliverySite {
    let site = DeliverySite::new(vec![repo.to_owned()]);
    match host {
        Some(host) => site.with_host(host),
        None => site,
    }
}

fn since() -> OffsetDateTime {
    clock::parse("2026-11-24T00:00:00Z").unwrap()
}

#[tokio::test]
async fn reads_the_issues_the_open_requests_and_the_releases_of_one_repository() {
    let gh = Arc::new(Scripted::new());
    let source = GithubDelivery::new(gh.clone());
    let facts = source
        .repo_facts(&site("acme/app", None), since(), "owner-request")
        .await
        .unwrap();
    assert_eq!(facts.closed_issues.len(), 1, "the 23rd is before the start");
    assert!(facts.closed_issues[0].is_request);
    let open: Vec<u64> = facts.open_requests.iter().map(|one| one.number).collect();
    assert_eq!(open, [21, 22]);
    assert_eq!(facts.releases[0].tag, "v0.7.0");

    let calls = gh.calls();
    assert_eq!(calls.len(), 3);
    assert!(calls[0].contains("repos/acme/app/issues") && calls[0].contains("state=closed"));
    assert!(
        calls[0].contains("since=2026-11-24T00:00:00Z"),
        "{}",
        calls[0]
    );
    assert!(
        calls[0].contains("select(.pull_request == null)"),
        "a pull request is no issue"
    );
    assert!(calls[1].contains("state=open") && calls[1].contains("labels=owner-request"));
    assert!(calls[2].contains("repos/acme/app/releases"));
    assert!(calls.iter().all(|call| !call.contains("--hostname")));
}

#[tokio::test]
async fn a_host_of_its_own_is_told_to_gh_and_a_bad_site_is_refused_before_any_read() {
    let gh = Arc::new(Scripted::new());
    let source = GithubDelivery::new(gh.clone());
    source
        .repo_facts(
            &site("acme/app", Some("git.acme.example")),
            since(),
            "owner-request",
        )
        .await
        .unwrap();
    assert!(gh
        .calls()
        .iter()
        .all(|call| call.contains("--hostname git.acme.example")));

    let gh = Arc::new(Scripted::new());
    let source = GithubDelivery::new(gh.clone());
    for bad in [
        site("acme/app", Some("https://git.acme.example")),
        site("not a repo", None),
        DeliverySite::new(vec!["acme/app".into(), "acme/web".into()]),
        DeliverySite::new(vec![]),
    ] {
        assert!(source.repo_facts(&bad, since(), "x").await.is_err());
        assert!(source.behind(&bad, "v1").await.is_err());
    }
    assert!(gh.calls().is_empty());
}

#[tokio::test]
async fn how_far_main_is_ahead_of_a_tag_is_asked_of_the_compare_of_that_tag() {
    let gh = Arc::new(Scripted::new());
    let source = GithubDelivery::new(gh.clone());
    let behind = source
        .behind(&site("acme/app", None), "v0.7.0")
        .await
        .unwrap();
    assert_eq!((behind.commits, behind.feat_commits), (5, Some(2)));
    assert!(
        gh.calls()[1].contains("repos/acme/app/compare/v0.7.0...main"),
        "{:?}",
        gh.calls()
    );
    let refused = source.behind(&site("acme/app", None), "v1/../x").await;
    assert!(refused.is_err());
    assert_eq!(gh.calls().len(), 2, "a tag with a slash is never sent");
}

#[tokio::test]
async fn a_failure_of_gh_says_why_in_words_that_hold_nothing_gh_printed() {
    let mut failing = Scripted::new();
    failing.fail_with = Some(GhError::RateLimited);
    let source = GithubDelivery::new(Arc::new(failing));
    let error = source
        .repo_facts(&site("acme/app", None), since(), "owner-request")
        .await
        .unwrap_err();
    assert_eq!(error.0, GhError::RateLimited.reason());
    let mut failing = Scripted::new();
    failing.fail_with = Some(GhError::NotLoggedIn);
    let source = GithubDelivery::new(Arc::new(failing));
    let error = source
        .behind(&site("acme/app", Some("git.acme.example")), "v1")
        .await
        .unwrap_err();
    assert_eq!(error.0, GhError::NotLoggedIn.own_host_reason());
}
