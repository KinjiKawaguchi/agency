use crate::{
    AccountKey, Filters, Group, InboxData, ItemKey, Row, adapter::Reply, filters::toggled,
};
use desktop_client::{
    Error, Result,
    inbox::{InboxSnapshot, RootChange},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadStatus {
    NotStarted,
    Loading,
    Ready,
    Failed(Error),
}

/// An opaque completion handle. Keep it with the read of the captured account's transport.
#[derive(Clone, Debug)]
pub struct Refresh(Arc<()>);

#[derive(Clone, Debug)]
pub struct Inbox {
    account: AccountKey,
    data: Option<Arc<InboxData>>,
    status: ReadStatus,
    pending: Option<Refresh>,
    filters: Filters,
    collapsed: BTreeSet<Group>,
    selected: Option<ItemKey>,
    acknowledged: Arc<BTreeMap<ItemKey, Vec<Reply>>>,
}

impl Inbox {
    pub fn new(account: AccountKey) -> Self {
        Self {
            account,
            data: None,
            status: ReadStatus::NotStarted,
            pending: None,
            filters: Filters::default(),
            collapsed: BTreeSet::new(),
            selected: None,
            acknowledged: Arc::new(BTreeMap::new()),
        }
    }

    /// Also call this when admission changes, even if the account key is unchanged.
    pub fn switch_account(&self, account: AccountKey) -> Self {
        Self::new(account)
    }

    pub fn account(&self) -> &AccountKey {
        &self.account
    }
    pub fn status(&self) -> ReadStatus {
        self.status
    }
    pub fn data(&self) -> Option<&InboxData> {
        self.data.as_deref()
    }
    pub fn filters(&self) -> &Filters {
        &self.filters
    }

    /// A refresh retains the last complete answer and supersedes every earlier attempt.
    pub fn begin_refresh(&self) -> (Self, Refresh) {
        let refresh = Refresh(Arc::new(()));
        (
            Self {
                status: ReadStatus::Loading,
                pending: Some(refresh.clone()),
                ..self.clone()
            },
            refresh,
        )
    }

    pub fn finish_refresh(
        &self,
        refresh: &Refresh,
        result: Result<InboxSnapshot>,
        root_title: impl Fn(&RootChange) -> String,
    ) -> Self {
        if !self
            .pending
            .as_ref()
            .is_some_and(|pending| Arc::ptr_eq(&pending.0, &refresh.0))
        {
            return self.clone();
        }
        match result
            .and_then(|snapshot| InboxData::from_snapshot(&self.account, snapshot, root_title))
        {
            // A read that missed a team does not replace one that read every team: that team's rows would go. The log
            // it got is told to the rows that stay.
            Ok(data) if self.data().is_some_and(InboxData::is_complete) && !data.is_complete() => {
                Self {
                    status: ReadStatus::Failed(
                        data.team_failure().unwrap_or(Error::InvalidResponse),
                    ),
                    pending: None,
                    data: match (self.data(), data.log()) {
                        (Some(held), Some(log)) => Some(Arc::new(held.told_of(log))),
                        _ => self.data.clone(),
                    },
                    ..self.clone()
                }
            }
            Ok(data) => Self {
                data: Some(Arc::new(data.after(self.data()))),
                status: ReadStatus::Ready,
                pending: None,
                ..self.clone()
            }
            .reconcile_selection(),
            Err(error) => Self {
                status: ReadStatus::Failed(error),
                pending: None,
                ..self.clone()
            },
        }
    }

    /// None means no complete answer yet. Some(empty) means a successful empty result.
    pub fn visible(&self) -> Option<Vec<&Row>> {
        self.data().map(|data| self.filters.select(data.rows()))
    }

    pub fn group_count(&self, group: Group) -> Option<usize> {
        self.visible()
            .map(|rows| rows.into_iter().filter(|row| row.group == group).count())
    }

    pub fn with_filters(&self, filters: Filters) -> Self {
        Self {
            filters,
            ..self.clone()
        }
        .reconcile_selection()
    }

    pub fn clear_filters(&self) -> Self {
        self.with_filters(Filters::default())
    }

    /// Reword retained data on a language change without another network read.
    pub fn with_root_titles(&self, root_title: impl Fn(&RootChange) -> String) -> Self {
        Self {
            data: self
                .data()
                .map(|data| Arc::new(data.with_root_titles(root_title))),
            ..self.clone()
        }
        .reconcile_selection()
    }

    pub fn expanded(&self, group: Group) -> bool {
        !self.filters.query().trim().is_empty() || !self.collapsed.contains(&group)
    }

    pub fn toggle_group(&self, group: Group) -> Self {
        Self {
            collapsed: toggled(&self.collapsed, group),
            ..self.clone()
        }
    }

    pub fn open(&self, key: &ItemKey) -> Self {
        let row = self
            .visible()
            .and_then(|rows| rows.into_iter().find(|row| &row.key == key));
        let Some(row) = row else {
            return self.clone();
        };
        Self {
            selected: Some(key.clone()),
            acknowledged: Arc::new(
                self.acknowledged
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .chain([(key.clone(), row.replies())])
                    .collect(),
            ),
            ..self.clone()
        }
    }

    pub fn close(&self) -> Self {
        Self {
            selected: None,
            ..self.clone()
        }
    }

    pub fn selected(&self) -> Option<&Row> {
        self.visible()?
            .into_iter()
            .find(|row| Some(&row.key) == self.selected.as_ref())
    }

    pub fn has_new_reply(&self, key: &ItemKey) -> bool {
        self.new_reply_count(key).is_some_and(|count| count > 0)
    }

    /// Counts only unacknowledged occurrences of reply content, never removals.
    pub fn new_reply_count(&self, key: &ItemKey) -> Option<usize> {
        let row = self.data()?.rows().iter().find(|row| &row.key == key)?;
        let replies = row.replies();
        let seen = self.acknowledged.get(key).map(Vec::as_slice).unwrap_or(&[]);
        Some(unread_replies(&replies, seen))
    }

    fn reconcile_selection(self) -> Self {
        if self.selected().is_some() {
            return self;
        }
        Self {
            selected: None,
            ..self
        }
    }
}

fn unread_replies(replies: &[Reply], seen: &[Reply]) -> usize {
    // Thread entries have no wire id. Match occurrences so identical appended posts count,
    // while removal or reordering of already presented content does not create news.
    replies
        .iter()
        .enumerate()
        .filter(|(index, reply)| {
            let presented = seen.iter().filter(|prior| *prior == *reply).count();
            let occurrences = replies[..=*index]
                .iter()
                .filter(|prior| *prior == *reply)
                .count();
            occurrences > presented
        })
        .count()
}
