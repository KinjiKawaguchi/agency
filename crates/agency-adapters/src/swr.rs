//! An answer kept for each team and served at once, then refreshed in the background (stale-while-
//! revalidate), so a read never waits for a team's runtime process unless nothing usable is in memory.
//! At most one run per team is in flight; readers that have to wait share it.
use agency_core::config::HostedTeam;
use agency_proto::runtime::RuntimeError;
use agency_proto::Id;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Team = (Id, Id);

/// One run of a team's command, made again for each refresh. It owns what it needs.
pub(crate) type Run<T> =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Result<T, RuntimeError>> + Send>> + Send + Sync>;

/// How many reads were answered from a young answer, from an old one (and started a refresh), and had to
/// wait for a run (nothing in memory, or too old), so cold reads can be told from warm ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadCounts {
    pub fresh: u64,
    pub stale: u64,
    pub cold: u64,
}

struct Kept<T> {
    at: Instant,
    answer: Result<T, RuntimeError>,
}

enum Look<T> {
    Fresh(Result<T, RuntimeError>),
    Stale(Result<T, RuntimeError>),
    Nothing,
}

struct Slot<T> {
    kept: Mutex<Option<Kept<T>>>,
    /// Held while a run is in flight: one run per team at a time, and a reader that must wait queues here.
    flight: Arc<tokio::sync::Mutex<()>>,
    /// Counts decisions: an answer from a run that began before one is not kept.
    epoch: AtomicU64,
}

impl<T: Clone + Send + 'static> Slot<T> {
    fn new() -> Self {
        Self {
            kept: Mutex::new(None),
            flight: Arc::new(tokio::sync::Mutex::new(())),
            epoch: AtomicU64::new(0),
        }
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Option<Kept<T>>> {
        self.kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn look(&self, fresh: Duration, max_stale: Duration) -> Look<T> {
        let kept = self.kept();
        let Some(one) = kept.as_ref() else {
            return Look::Nothing;
        };
        let age = one.at.elapsed();
        if age < fresh {
            Look::Fresh(one.answer.clone())
        } else if age < max_stale && one.answer.is_ok() {
            Look::Stale(one.answer.clone())
        } else {
            Look::Nothing
        }
    }

    /// Keeps `answer`, except that a failure does not replace a good answer that can still be served (it is
    /// younger than `max_stale`). One that can no longer be served is replaced by the failure, so the readers
    /// waiting for this run share it for a while and do not each run the failing command.
    fn keep(&self, answer: Result<T, RuntimeError>, max_stale: Duration) {
        let mut kept = self.kept();
        let has_servable_good = kept
            .as_ref()
            .is_some_and(|one| one.answer.is_ok() && one.at.elapsed() < max_stale);
        if answer.is_err() && has_servable_good {
            return;
        }
        *kept = Some(Kept {
            at: Instant::now(),
            answer,
        });
    }

    /// Runs the command and keeps its answer, unless a decision came meanwhile and made it out of date.
    /// The caller holds `flight`.
    async fn run_and_keep(&self, run: &Run<T>, max_stale: Duration) -> Result<T, RuntimeError> {
        let epoch = self.epoch.load(Ordering::SeqCst);
        let answer = run().await;
        if self.epoch.load(Ordering::SeqCst) == epoch {
            self.keep(answer.clone(), max_stale);
        }
        answer
    }

    /// Starts a refresh unless a run is already in flight.
    fn refresh_in_background(self: &Arc<Self>, run: Run<T>, max_stale: Duration) {
        let Ok(flight) = self.flight.clone().try_lock_owned() else {
            return;
        };
        let slot = self.clone();
        tokio::spawn(async move {
            let _ = slot.run_and_keep(&run, max_stale).await;
            drop(flight);
        });
    }
}

/// The answer of a run that is a task of its own.
async fn joined<T>(
    run: tokio::task::JoinHandle<Result<T, RuntimeError>>,
) -> Result<T, RuntimeError> {
    run.await.unwrap_or_else(|_| {
        Err(RuntimeError {
            status: 500,
            message: "the read of the team's runtime stopped".into(),
        })
    })
}

pub(crate) struct Swr<T> {
    slots: Mutex<HashMap<Team, Arc<Slot<T>>>>,
    /// An answer younger than this is served as it is.
    fresh: Duration,
    /// An answer younger than this and older than `fresh` is served at once and refreshed in the
    /// background; an older one is not served.
    max_stale: Duration,
    counts: Mutex<ReadCounts>,
}

impl<T: Clone + Send + 'static> Swr<T> {
    pub fn new(fresh: Duration, max_stale: Duration) -> Self {
        Self {
            slots: Mutex::default(),
            fresh,
            max_stale,
            counts: Mutex::default(),
        }
    }

    pub fn fresh(&self) -> Duration {
        self.fresh
    }

    fn slot(&self, team: &HostedTeam) -> Arc<Slot<T>> {
        let mut slots = self
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = (team.org.clone(), team.team.clone());
        slots
            .entry(key)
            .or_insert_with(|| Arc::new(Slot::new()))
            .clone()
    }

    fn count(&self, change: impl FnOnce(&mut ReadCounts)) {
        let mut counts = self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        change(&mut counts);
    }

    pub fn counts(&self) -> ReadCounts {
        *self
            .counts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The answer for `team`: a young one as it is; an old one at once, with a refresh started; and, only
    /// with nothing usable in memory, one from a run that this read waits for (or joins, if one is in flight).
    /// That run is a task of its own, so a reader that stops waiting (a list that gives up on a slow team) does
    /// not cancel it: its answer is kept for the next read.
    pub async fn get(&self, team: &HostedTeam, run: Run<T>) -> Result<T, RuntimeError> {
        let slot = self.slot(team);
        match slot.look(self.fresh, self.max_stale) {
            Look::Fresh(answer) => {
                self.count(|counts| counts.fresh += 1);
                return answer;
            }
            Look::Stale(answer) => {
                self.count(|counts| counts.stale += 1);
                slot.refresh_in_background(run, self.max_stale);
                return answer;
            }
            Look::Nothing => self.count(|counts| counts.cold += 1),
        }
        let (fresh, max_stale) = (self.fresh, self.max_stale);
        joined(tokio::spawn(async move {
            let _flight = slot.flight.clone().lock_owned().await;
            if let Look::Fresh(answer) = slot.look(fresh, max_stale) {
                return answer;
            }
            slot.run_and_keep(&run, max_stale).await
        }))
        .await
    }

    /// The answer of a run that begins after this call, kept for the reads that follow. What is kept stays served
    /// meanwhile. The run is a task of its own, as `get`'s is.
    pub async fn get_anew(&self, team: &HostedTeam, run: Run<T>) -> Result<T, RuntimeError> {
        let (slot, max_stale) = (self.slot(team), self.max_stale);
        joined(tokio::spawn(async move {
            let _flight = slot.flight.clone().lock_owned().await;
            slot.run_and_keep(&run, max_stale).await
        }))
        .await
    }

    /// Drops what is kept for `team` after a decision, and starts a run at once, so the read that follows
    /// finds a fresh answer or joins the run already in flight.
    pub fn invalidate_and_refresh(&self, team: &HostedTeam, run: Run<T>) {
        let slot = self.slot(team);
        slot.epoch.fetch_add(1, Ordering::SeqCst);
        *slot.kept() = None;
        let flight = slot.flight.clone();
        let max_stale = self.max_stale;
        tokio::spawn(async move {
            let _flight = flight.lock().await;
            let _ = slot.run_and_keep(&run, max_stale).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_core::config::RuntimeCommand;

    fn team() -> HostedTeam {
        let id = |raw: &str| Id::parse(raw).unwrap();
        HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec!["/nonexistent".into()]),
        )
    }

    #[tokio::test]
    async fn a_cold_read_given_up_on_still_keeps_its_answer_for_the_next_read() {
        let swr: Swr<u32> = Swr::new(Duration::from_secs(60), Duration::from_secs(600));
        let release = Arc::new(tokio::sync::Notify::new());
        let runs = Arc::new(AtomicU64::new(0));
        let run: Run<u32> = {
            let (release, runs) = (release.clone(), runs.clone());
            Arc::new(move || {
                let (release, runs) = (release.clone(), runs.clone());
                Box::pin(async move {
                    runs.fetch_add(1, Ordering::SeqCst);
                    release.notified().await;
                    Ok(7)
                })
            })
        };
        let given_up =
            tokio::time::timeout(Duration::from_millis(50), swr.get(&team(), run.clone())).await;
        assert!(given_up.is_err(), "the run waits to be released");
        release.notify_one();
        let next = tokio::time::timeout(Duration::from_secs(5), swr.get(&team(), run))
            .await
            .expect("the next read is answered");
        assert_eq!(next.unwrap(), 7);
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "the next read has the answer of the run given up on, not a run of its own"
        );
    }

    /// A run that was under way may have read the team before the moment that is asked about.
    #[tokio::test]
    async fn a_read_anew_takes_neither_what_is_kept_nor_a_run_under_way() {
        let swr: Arc<Swr<u64>> =
            Arc::new(Swr::new(Duration::from_secs(60), Duration::from_secs(600)));
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let runs = Arc::new(AtomicU64::new(0));
        let run: Run<u64> = {
            let (gate, runs) = (gate.clone(), runs.clone());
            Arc::new(move || {
                let (gate, runs) = (gate.clone(), runs.clone());
                Box::pin(async move {
                    let number = runs.fetch_add(1, Ordering::SeqCst) + 1;
                    gate.acquire().await.unwrap().forget();
                    Ok(number)
                })
            })
        };
        let under_way = {
            let (swr, run) = (swr.clone(), run.clone());
            tokio::spawn(async move { swr.get(&team(), run).await })
        };
        while runs.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        gate.add_permits(3);
        assert_eq!(swr.get_anew(&team(), run.clone()).await.unwrap(), 2);
        assert_eq!(under_way.await.unwrap().unwrap(), 1);
        assert_eq!(swr.get_anew(&team(), run.clone()).await.unwrap(), 3);
        let kept = swr.get(&team(), run).await.unwrap();
        assert_eq!(kept, 3, "it is kept for the reads that follow");
    }
}
