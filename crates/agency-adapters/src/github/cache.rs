//! Keeps what GitHub said for each repository, so that a screen that is read often neither spends the rate limit
//! of the machine's `gh` login nor waits for a read of GitHub, which takes tens of seconds for a busy repository:
//!
//! - **One read for each repository.** What is kept is a repository's, on its host, whatever teams ask and in
//!   whatever order they list it, so teams that share a repository read it once; the repositories of one question
//!   are read together.
//! - **Stale while it reads again.** What is younger than `fresh_for` is served as it is. What is older, up to
//!   `stale_for`, is served at once too, with how old it is (`DeliveryFacts::age`), and a read that
//!   replaces it starts in the background. Only when nothing usable is kept does a question wait for a read, and
//!   then for at most the time it is given: the read goes on after that, for the next question.
//! - **One read at a time** for a repository: a question that finds it under way waits for it.
//!
//! What is kept covers the questions whose period starts at or after its own start, since the facts of an earlier
//! start hold every pull request a later one asks for (the numbers only count what merged in their period).
//! Nothing is written to disk, and a failed read is never kept.
use super::memo::Memo;
use super::read_at::ReadAt;
use agency_core::config::DeliverySite;
use agency_core::delivery::DeliveryFacts;
use agency_core::ports::{
    Behind, Clock, DeliveryError, DeliverySource, OpenIssues, RepoFacts, STILL_BEING_READ,
};
use agency_proto::clock::OffsetDateTime;
use async_trait::async_trait;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// A repository on a host, in lower case (names ignore case); the host is `None` for github.com.
type Key = (Option<String>, String);

/// What one read of one repository brought.
struct Kept {
    at: ReadAt,
    since: OffsetDateTime,
    facts: DeliveryFacts,
}

/// The outcome of a read that is under way, which everyone waiting for it shares.
type Outcome = Option<Result<Arc<Kept>, String>>;

#[derive(Default)]
struct Slot {
    kept: Mutex<Option<Arc<Kept>>>,
    flight: Mutex<Option<watch::Receiver<Outcome>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

enum Look {
    Fresh(Arc<Kept>),
    Stale(Arc<Kept>),
    Nothing,
}

struct Shared<D> {
    source: D,
    fresh_for: Duration,
    stale_for: Duration,
    clock: Arc<dyn Clock>,
    slots: Mutex<HashMap<Key, Arc<Slot>>>,
    /// What a review of progress reads besides the pull requests, by what it asked.
    repo_facts: Memo<RepoFacts>,
    behind: Memo<Behind>,
    open_issues: Memo<OpenIssues>,
    releases: Memo<BTreeMap<String, OffsetDateTime>>,
}

pub struct CachedDelivery<D> {
    shared: Arc<Shared<D>>,
}

impl<D> CachedDelivery<D> {
    /// `fresh_for` is how long what was read is served without reading again; `stale_for` how long it is served
    /// while a read replaces it; the ages are told by `clock`, which counts the time the machine slept.
    pub fn new(source: D, fresh_for: Duration, stale_for: Duration, clock: Arc<dyn Clock>) -> Self {
        Self {
            shared: Arc::new(Shared {
                source,
                fresh_for,
                stale_for,
                slots: Mutex::default(),
                clock: clock.clone(),
                repo_facts: Memo::new(fresh_for, stale_for, clock.clone()),
                behind: Memo::new(fresh_for, stale_for, clock.clone()),
                open_issues: Memo::new(fresh_for, stale_for, clock.clone()),
                releases: Memo::new(fresh_for, stale_for, clock),
            }),
        }
    }
}

impl Slot {
    fn look<D>(&self, since: OffsetDateTime, shared: &Shared<D>) -> Look {
        let Some(kept) = locked(&self.kept).clone() else {
            return Look::Nothing;
        };
        if kept.since > since {
            return Look::Nothing;
        }
        let age = kept.at.age(&*shared.clock);
        if age < shared.fresh_for {
            Look::Fresh(kept)
        } else if age < shared.stale_for {
            Look::Stale(kept)
        } else {
            Look::Nothing
        }
    }
}

impl<D: DeliverySource + 'static> Shared<D> {
    fn slot(&self, key: &Key) -> Arc<Slot> {
        locked(&self.slots).entry(key.clone()).or_default().clone()
    }

    /// Starts a read of the repository unless one is under way, and returns what waits for its outcome.
    fn read(
        self: &Arc<Self>,
        slot: &Arc<Slot>,
        site: DeliverySite,
        since: OffsetDateTime,
    ) -> watch::Receiver<Outcome> {
        let mut flight = locked(&slot.flight);
        if let Some(under_way) = flight.as_ref().filter(|rx| rx.borrow().is_none()) {
            return under_way.clone();
        }
        let (tell, receiver) = watch::channel(None);
        *flight = Some(receiver.clone());
        let (shared, slot) = (self.clone(), slot.clone());
        // As old as its beginning: what changed while it was being read may not be in it.
        let at = ReadAt::now(&*shared.clock);
        tokio::spawn(async move {
            let outcome = shared.source.facts(&site, since).await.map(|facts| {
                let kept = Arc::new(Kept { at, since, facts });
                *locked(&slot.kept) = Some(kept.clone());
                kept
            });
            let _ = tell.send(Some(outcome.map_err(|error| error.0)));
        });
        receiver
    }

    /// What is known of one repository: kept, or read, waiting for a read at most until `deadline`.
    async fn repository(
        self: &Arc<Self>,
        key: &Key,
        since: OffsetDateTime,
        deadline: Instant,
    ) -> Result<Arc<Kept>, DeliveryError> {
        let slot = self.slot(key);
        let site = || {
            let site = DeliverySite::new(vec![key.1.clone()]);
            match &key.0 {
                Some(host) => site.with_host(host),
                None => site,
            }
        };
        loop {
            match slot.look(since, self) {
                Look::Fresh(kept) => return Ok(kept),
                Look::Stale(kept) => {
                    self.read(&slot, site(), since);
                    return Ok(kept);
                }
                Look::Nothing => {}
            }
            let mut outcome = self.read(&slot, site(), since);
            let left = deadline.saturating_duration_since(Instant::now());
            let finished = tokio::time::timeout(left, outcome.wait_for(Option::is_some)).await;
            let Ok(Ok(finished)) = finished else {
                return Err(DeliveryError(STILL_BEING_READ.into()));
            };
            match finished.clone() {
                Some(Ok(kept)) if kept.since <= since => return Ok(kept),
                Some(Ok(_)) => {}
                Some(Err(reason)) => return Err(DeliveryError(reason)),
                None => return Err(DeliveryError(STILL_BEING_READ.into())),
            }
        }
    }
}

#[async_trait]
impl<D: DeliverySource + 'static> DeliverySource for CachedDelivery<D> {
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError> {
        self.facts_within(site, since, Duration::from_secs(3600))
            .await
    }

    async fn repo_facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        request_label: &str,
    ) -> Result<RepoFacts, DeliveryError> {
        self.repo_facts_within(site, since, request_label, Duration::from_secs(3600))
            .await
    }

    /// Kept for each repository, period and label, as the pull requests are: served at once while a read replaces it,
    /// and a question that finds nothing kept waits for the read at most `wait`.
    async fn repo_facts_within(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        request_label: &str,
        wait: Duration,
    ) -> Result<RepoFacts, DeliveryError> {
        let key = format!(
            "{:?}|{}|{}|{request_label}",
            site.host,
            site.repos
                .first()
                .map(|repo| repo.to_ascii_lowercase())
                .unwrap_or_default(),
            since.unix_timestamp()
        );
        let (shared, site, label) = (self.shared.clone(), site.clone(), request_label.to_owned());
        let kept = self
            .shared
            .repo_facts
            .get(&key, wait, move || {
                let (shared, site, label) = (shared.clone(), site.clone(), label.clone());
                async move { shared.source.repo_facts(&site, since, &label).await }
            })
            .await?;
        Ok((*kept).clone())
    }

    async fn open_issues(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
    ) -> Result<OpenIssues, DeliveryError> {
        self.open_issues_within(site, opened_before, Duration::from_secs(3600))
            .await
    }

    /// Kept for the repositories and the time asked about, as the pull requests are.
    async fn open_issues_within(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
        wait: Duration,
    ) -> Result<OpenIssues, DeliveryError> {
        let key = format!(
            "{:?}|{}|{}",
            site.host,
            site.repos.join(",").to_ascii_lowercase(),
            opened_before.unix_timestamp()
        );
        let (shared, site) = (self.shared.clone(), site.clone());
        let kept = self
            .shared
            .open_issues
            .get(&key, wait, move || {
                let (shared, site) = (shared.clone(), site.clone());
                async move { shared.source.open_issues(&site, opened_before).await }
            })
            .await?;
        Ok(*kept)
    }

    async fn behind(&self, site: &DeliverySite, tag: &str) -> Result<Behind, DeliveryError> {
        self.behind_within(site, tag, Duration::from_secs(3600))
            .await
    }

    async fn releases_published_within(
        &self,
        wait: Duration,
    ) -> Result<BTreeMap<String, OffsetDateTime>, DeliveryError> {
        let shared = self.shared.clone();
        let kept = self
            .shared
            .releases
            .get("agency", wait, move || {
                let shared = shared.clone();
                async move { shared.source.releases_published_within(wait).await }
            })
            .await?;
        Ok((*kept).clone())
    }

    async fn behind_within(
        &self,
        site: &DeliverySite,
        tag: &str,
        wait: Duration,
    ) -> Result<Behind, DeliveryError> {
        let key = format!(
            "{:?}|{}|{tag}",
            site.host,
            site.repos
                .first()
                .map(|repo| repo.to_ascii_lowercase())
                .unwrap_or_default()
        );
        let (shared, site, tag) = (self.shared.clone(), site.clone(), tag.to_owned());
        let kept = self
            .shared
            .behind
            .get(&key, wait, move || {
                let (shared, site, tag) = (shared.clone(), site.clone(), tag.clone());
                async move { shared.source.behind(&site, &tag).await }
            })
            .await?;
        Ok(*kept)
    }

    async fn facts_within(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        wait: Duration,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let deadline = Instant::now() + wait;
        // Each repository once, as the question spells it, which is the name its facts carry in the answer.
        let mut asked: Vec<(Key, &String)> = vec![];
        for repo in &site.repos {
            let key = (site.host.clone(), repo.to_ascii_lowercase());
            if !asked.iter().any(|(one, _)| one == &key) {
                asked.push((key, repo));
            }
        }
        let reads = asked
            .iter()
            .map(|(key, _)| self.shared.repository(key, since, deadline));
        let kept = futures_util::future::join_all(reads).await;
        let mut facts = DeliveryFacts::default();
        for ((_, spelling), one) in asked.iter().zip(kept) {
            let one = one?;
            let named = |repo: &str| {
                if repo.eq_ignore_ascii_case(spelling) {
                    (*spelling).clone()
                } else {
                    repo.to_owned()
                }
            };
            facts
                .pull_requests
                .extend(one.facts.pull_requests.iter().cloned().map(|mut pr| {
                    pr.repo = named(&pr.repo);
                    pr
                }));
            facts
                .runs
                .extend(one.facts.runs.iter().cloned().map(|mut run| {
                    run.repo = named(&run.repo);
                    run
                }));
            let age = one.at.age(&*self.shared.clock);
            facts.age = Some(facts.age.map_or(age, |oldest| oldest.max(age)));
        }
        Ok(facts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryDelivery;
    use crate::system::SystemClock;
    use agency_proto::clock;

    fn at(raw: &str) -> OffsetDateTime {
        clock::parse(raw).unwrap()
    }

    fn cached(
        fresh_for: Duration,
        stale_for: Duration,
        delay: Duration,
    ) -> (CachedDelivery<MemoryDelivery>, MemoryDelivery) {
        let memory = MemoryDelivery::default();
        {
            let mut state = memory.0.lock().unwrap();
            state.facts = Some(Ok(DeliveryFacts::default()));
            state.delay = delay;
        }
        (
            CachedDelivery::new(memory.clone(), fresh_for, stale_for, Arc::new(SystemClock)),
            memory,
        )
    }

    fn minute() -> Duration {
        Duration::from_secs(60)
    }

    fn source(host: Option<&str>, repos: &[&str]) -> DeliverySite {
        let site = DeliverySite::new(repos.iter().map(|repo| repo.to_string()).collect());
        match host {
            Some(host) => site.with_host(host),
            None => site,
        }
    }

    fn asked(memory: &MemoryDelivery) -> Vec<(DeliverySite, OffsetDateTime)> {
        memory.0.lock().unwrap().asked.clone()
    }

    #[tokio::test]
    async fn answers_the_same_question_from_memory_for_a_while() {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        let first = delivery.facts(&repos, since).await.unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        let second = delivery.facts(&repos, since).await.unwrap();
        assert_eq!(asked(&memory).len(), 1);
        assert!(
            second.age.unwrap() >= first.age.unwrap() + Duration::from_millis(30),
            "the same read, and it says how old it is now"
        );
    }

    #[tokio::test]
    async fn teams_that_share_a_repository_read_it_once_whatever_order_they_list_it_in() {
        let (delivery, memory) = cached(minute(), minute(), Duration::from_millis(50));
        let since = at("2026-11-10T00:00:00Z");
        let sites = [
            source(None, &["acme/app", "acme/web"]),
            source(None, &["acme/web", "acme/app"]),
            source(None, &["ACME/App"]),
            source(Some("github.com"), &["acme/web"]),
        ];
        let reads = sites.iter().map(|site| delivery.facts(site, since));
        for answer in futures_util::future::join_all(reads).await {
            answer.unwrap();
        }
        let mut repos: Vec<String> = asked(&memory)
            .into_iter()
            .flat_map(|(site, _)| site.repos)
            .collect();
        repos.sort();
        assert_eq!(
            repos,
            ["acme/app", "acme/web"],
            "two repositories, two reads"
        );
    }

    #[tokio::test]
    async fn another_repository_or_host_is_another_question() {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        let since = at("2026-11-10T00:00:00Z");
        for site in [
            source(None, &["acme/app"]),
            source(None, &["acme/web"]),
            source(Some("git.example.test"), &["acme/app"]),
            source(Some("Git.Example.Test"), &["acme/app"]),
        ] {
            delivery.facts(&site, since).await.unwrap();
        }
        assert_eq!(
            asked(&memory).len(),
            3,
            "the same repository on another host is another, and a host is the same in any case"
        );
    }

    #[tokio::test]
    async fn what_is_kept_covers_a_later_start_and_not_an_earlier_one() {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        let repos = source(None, &["acme/app"]);
        delivery
            .facts(&repos, at("2026-11-10T00:00:00Z"))
            .await
            .unwrap();
        delivery
            .facts(&repos, at("2026-11-12T00:00:00Z"))
            .await
            .unwrap();
        assert_eq!(asked(&memory).len(), 1, "a later start is covered");
        delivery
            .facts(&repos, at("2026-11-08T00:00:00Z"))
            .await
            .unwrap();
        assert_eq!(asked(&memory).len(), 2, "an earlier start is not");
    }

    #[tokio::test]
    async fn old_numbers_are_served_at_once_while_a_read_replaces_them() {
        let (delivery, memory) = cached(Duration::from_millis(20), minute(), Duration::ZERO);
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        delivery.facts(&repos, since).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        memory.0.lock().unwrap().delay = Duration::from_millis(300);
        let began = Instant::now();
        let second = delivery.facts(&repos, since).await.unwrap();
        assert!(
            began.elapsed() < Duration::from_millis(150),
            "it did not wait for the read: {:?}",
            began.elapsed()
        );
        assert!(
            second.age.unwrap() >= Duration::from_millis(50),
            "the old numbers, with their age: {:?}",
            second.age
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(
            asked(&memory).len(),
            2,
            "the read went on in the background"
        );
        let third = delivery.facts(&repos, since).await.unwrap();
        // As old as the read that began at the second question, not as the one before it.
        assert!(
            third.age.unwrap() < began.elapsed() + Duration::from_millis(100),
            "and its numbers are served next: {:?}",
            third.age
        );
    }

    #[tokio::test]
    async fn numbers_older_than_the_day_are_waited_for() {
        let (delivery, memory) = cached(
            Duration::from_millis(10),
            Duration::from_millis(30),
            Duration::ZERO,
        );
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        delivery.facts(&repos, since).await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        let again = delivery.facts(&repos, since).await.unwrap();
        assert_eq!(asked(&memory).len(), 2);
        assert!(again.age.unwrap() < Duration::from_millis(30), "a new read");
    }

    /// A source whose read is held until the test lets it go, so that what a question does while a read is under way
    /// does not depend on how long the machine takes (a read of a fixed delay raced the clock of a busy one).
    #[derive(Clone)]
    struct Held {
        memory: MemoryDelivery,
        gate: Arc<tokio::sync::Notify>,
    }

    #[async_trait]
    impl DeliverySource for Held {
        async fn facts(
            &self,
            site: &DeliverySite,
            since: OffsetDateTime,
        ) -> Result<DeliveryFacts, DeliveryError> {
            self.memory
                .0
                .lock()
                .unwrap()
                .asked
                .push((site.clone(), since));
            self.gate.notified().await;
            Ok(DeliveryFacts::default())
        }
    }

    #[tokio::test]
    async fn a_question_that_finds_nothing_waits_only_as_long_as_it_is_given_and_the_read_goes_on()
    {
        let memory = MemoryDelivery::default();
        let gate = Arc::new(tokio::sync::Notify::new());
        let delivery = CachedDelivery::new(
            Held {
                memory: memory.clone(),
                gate: gate.clone(),
            },
            minute(),
            minute(),
            Arc::new(SystemClock),
        );
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        // The read cannot end until the gate is opened, so a question that gave up did not wait for it. The guard only
        // turns a question that waits for the read after all into a failure, instead of a test that never ends.
        let began = Instant::now();
        let early = tokio::time::timeout(
            Duration::from_secs(30),
            delivery.facts_within(&repos, since, Duration::from_millis(40)),
        )
        .await
        .expect("the question waited for the read, not only as long as it was given")
        .unwrap_err();
        assert_eq!(early.0, STILL_BEING_READ);
        // It waited as long as it was given: a question that gives up at once would also return while the read is held.
        // (Only a lower bound: a slow machine cannot make this fail.)
        assert!(
            began.elapsed() >= Duration::from_millis(40),
            "it gave up before the time it was given: {:?}",
            began.elapsed()
        );
        // A second question while it is under way joins it, and does not make another read.
        let joined = delivery.facts_within(&repos, since, Duration::from_secs(30));
        gate.notify_one();
        let joined = tokio::time::timeout(Duration::from_secs(30), joined)
            .await
            .expect("the second question did not join the read that was under way");
        assert!(joined.is_ok(), "{joined:?}");
        assert_eq!(asked(&memory).len(), 1, "one read for both questions");
    }

    #[tokio::test]
    async fn a_failed_read_is_not_kept_and_does_not_replace_what_can_still_be_served() {
        let (delivery, memory) = cached(Duration::from_millis(20), minute(), Duration::ZERO);
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        delivery.facts(&repos, since).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        memory.0.lock().unwrap().facts = Some(Err("GitHub is down".into()));
        let served = delivery.facts(&repos, since).await.unwrap();
        assert!(
            served.age.unwrap() >= Duration::from_millis(50),
            "the old numbers are still served"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        let still = delivery.facts(&repos, since).await.unwrap();
        assert!(
            still.age.unwrap() >= Duration::from_millis(100),
            "the failed read replaced nothing: {:?}",
            still.age
        );

        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        memory.0.lock().unwrap().facts = Some(Err("GitHub is down".into()));
        let other = at("2026-11-12T00:00:00Z");
        assert_eq!(
            delivery.facts(&repos, other).await.unwrap_err().0,
            "GitHub is down"
        );
        memory.0.lock().unwrap().facts = Some(Ok(DeliveryFacts::default()));
        delivery.facts(&repos, other).await.unwrap();
        assert_eq!(asked(&memory).len(), 2, "the failure was not kept");
    }

    #[tokio::test]
    async fn the_answer_is_as_old_as_the_oldest_repository_it_is_made_of() {
        let (delivery, _memory) = cached(minute(), minute(), Duration::ZERO);
        let since = at("2026-11-10T00:00:00Z");
        let app = delivery
            .facts(&source(None, &["acme/app"]), since)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        let both = delivery
            .facts(&source(None, &["acme/app", "acme/web"]), since)
            .await
            .unwrap();
        assert!(
            both.age.unwrap() >= app.age.unwrap() + Duration::from_millis(30),
            "app was read first, and the answer is as old as it"
        );
    }

    fn with_repo(memory: &MemoryDelivery, repo: &str) {
        memory.0.lock().unwrap().repos.insert(
            repo.to_owned(),
            Ok(RepoFacts {
                issues_closed: 5,
                requests_closed: 2,
                ..RepoFacts::default()
            }),
        );
    }

    fn reads(memory: &MemoryDelivery) -> usize {
        memory.0.lock().unwrap().labels_asked.len()
    }

    #[tokio::test]
    async fn the_issues_and_requests_of_a_repository_are_kept_for_each_period_and_label() {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        with_repo(&memory, "acme/app");
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        for _ in 0..3 {
            let facts = delivery
                .repo_facts(&repos, since, "owner-request")
                .await
                .unwrap();
            assert_eq!((facts.issues_closed, facts.requests_closed), (5, 2));
        }
        assert_eq!(reads(&memory), 1, "read once, and served from memory twice");
        delivery
            .repo_facts(&source(None, &["ACME/App"]), since, "owner-request")
            .await
            .unwrap();
        assert_eq!(reads(&memory), 1, "a repository's name ignores case");
        delivery
            .repo_facts(&repos, at("2026-11-11T00:00:00Z"), "owner-request")
            .await
            .unwrap();
        delivery.repo_facts(&repos, since, "ask").await.unwrap();
        assert_eq!(
            reads(&memory),
            3,
            "another period and another label are other questions"
        );
    }

    #[tokio::test]
    async fn a_question_that_finds_nothing_kept_waits_only_as_long_as_it_is_given_and_the_read_goes_on(
    ) {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        memory.0.lock().unwrap().repo_delay = Duration::from_millis(200);
        with_repo(&memory, "acme/app");
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        let started = Instant::now();
        let first = delivery
            .repo_facts_within(&repos, since, "owner-request", Duration::from_millis(20))
            .await;
        assert_eq!(first.unwrap_err().0, STILL_BEING_READ);
        assert!(
            started.elapsed() < Duration::from_millis(150),
            "it did not wait for the read"
        );
        let again = delivery
            .repo_facts_within(&repos, since, "owner-request", Duration::from_millis(20))
            .await;
        assert_eq!(
            again.unwrap_err().0,
            STILL_BEING_READ,
            "the same read, still under way"
        );
        tokio::time::sleep(Duration::from_millis(300)).await;
        let later = delivery
            .repo_facts_within(&repos, since, "owner-request", Duration::from_millis(20))
            .await
            .unwrap();
        assert_eq!(
            later.issues_closed, 5,
            "what the read brought, which no question waited for"
        );
        assert_eq!(reads(&memory), 1, "one read for all three questions");
    }

    #[tokio::test]
    async fn what_is_old_is_served_at_once_while_a_read_replaces_it() {
        let (delivery, memory) = cached(Duration::from_millis(10), minute(), Duration::ZERO);
        with_repo(&memory, "acme/app");
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        delivery
            .repo_facts(&repos, since, "owner-request")
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        memory.0.lock().unwrap().repo_delay = Duration::from_millis(200);
        let started = Instant::now();
        let old = delivery
            .repo_facts_within(&repos, since, "owner-request", Duration::from_millis(20))
            .await
            .unwrap();
        assert_eq!(old.issues_closed, 5);
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "served at once"
        );
        tokio::time::sleep(Duration::from_millis(350)).await;
        assert_eq!(reads(&memory), 2, "and read again in the background");
    }

    #[tokio::test]
    async fn a_failed_read_is_not_kept_and_a_distance_from_a_tag_is_kept_like_the_rest() {
        let (delivery, memory) = cached(minute(), minute(), Duration::ZERO);
        let repos = source(None, &["acme/app"]);
        let since = at("2026-11-10T00:00:00Z");
        let failed = delivery.repo_facts(&repos, since, "owner-request").await;
        assert_eq!(failed.unwrap_err().0, "GitHub did not answer the request");
        with_repo(&memory, "acme/app");
        delivery
            .repo_facts(&repos, since, "owner-request")
            .await
            .unwrap();
        assert_eq!(reads(&memory), 2, "the failure was not kept");

        memory.0.lock().unwrap().behind.insert(
            "v0.7.0".into(),
            Ok(Behind {
                commits: 12,
                feat_commits: Some(4),
            }),
        );
        for _ in 0..3 {
            let behind = delivery.behind(&repos, "v0.7.0").await.unwrap();
            assert_eq!(behind.commits, 12);
        }
        delivery.behind(&repos, "v0.6.0").await.unwrap_err();
        let tags = memory.0.lock().unwrap().behind_asked.clone();
        assert_eq!(
            tags,
            ["v0.7.0", "v0.6.0"],
            "one read for a tag, and another for another"
        );
    }
}

#[cfg(test)]
mod releases;
#[cfg(test)]
mod sleep;
