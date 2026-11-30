use crate::{Filters, Kind, Request, search::toggled};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub enum ReadState {
    Loading,
    Ready(Vec<Request>),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Inbox {
    pub read: ReadState,
    pub filters: Filters,
    pub collapsed: BTreeSet<Kind>,
    pub selected: Option<String>,
    pub acknowledged: BTreeSet<String>,
}

impl Inbox {
    pub fn new(read: ReadState) -> Self {
        Self {
            read,
            filters: Filters::default(),
            collapsed: BTreeSet::new(),
            selected: None,
            acknowledged: BTreeSet::new(),
        }
    }

    pub fn with_filters(&self, filters: Filters) -> Self {
        Self {
            filters,
            ..self.clone()
        }
    }

    pub fn with_read(&self, read: ReadState) -> Self {
        let selected = match &read {
            ReadState::Ready(rows) => self
                .selected
                .as_ref()
                .filter(|id| rows.iter().any(|row| &row.id == *id))
                .cloned(),
            _ => self.selected.clone(),
        };
        Self {
            read,
            selected,
            ..self.clone()
        }
    }

    pub fn visible(&self) -> Vec<&Request> {
        match &self.read {
            ReadState::Ready(rows) => rows
                .iter()
                .filter(|row| self.filters.matches(row))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn expanded(&self, kind: Kind) -> bool {
        !self.filters.query.trim().is_empty() || !self.collapsed.contains(&kind)
    }

    pub fn toggle_group(&self, kind: Kind) -> Self {
        Self {
            collapsed: toggled(&self.collapsed, kind),
            ..self.clone()
        }
    }

    pub fn open(&self, id: &str) -> Self {
        if !self.visible().iter().any(|row| row.id == id) {
            return self.clone();
        }
        Self {
            selected: Some(id.to_owned()),
            acknowledged: self
                .acknowledged
                .iter()
                .cloned()
                .chain([id.to_owned()])
                .collect(),
            ..self.clone()
        }
    }

    pub fn close(&self) -> Self {
        Self {
            selected: None,
            ..self.clone()
        }
    }

    pub fn selected_request(&self) -> Option<&Request> {
        self.visible()
            .into_iter()
            .find(|row| Some(&row.id) == self.selected.as_ref())
    }

    pub fn has_new_reply(&self, row: &Request) -> bool {
        row.new_reply && !self.acknowledged.contains(&row.id)
    }

    pub fn step(&self, forward: bool) -> Self {
        let rows: Vec<_> = Kind::ALL
            .into_iter()
            .flat_map(|kind| {
                self.visible()
                    .into_iter()
                    .filter(move |row| row.kind == kind && self.expanded(kind))
            })
            .collect();
        if rows.is_empty() {
            return self.clone();
        }
        let current = rows
            .iter()
            .position(|row| Some(&row.id) == self.selected.as_ref());
        let next = match (current, forward) {
            (Some(i), true) => (i + 1).min(rows.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => 0,
        };
        self.open(&rows[next].id)
    }
}
