//! Which of a linked KPI's numbers are those of the attachment it is linked to (`kpi-link-starts.json`). A number names
//! the plugin that gave it and no unit, so without this a link moved to another unit's attachment of the same plugin
//! would hand that unit the numbers of the first ("A unit's readings" in docs/protocol.md). A KPI's numbers are only
//! ever added to, so how many it had when the link was made tells the two apart, also within one second.
use super::KeptSource;
use agency_proto::Id;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkStarts {
    pub starts: Vec<LinkStart>,
}

/// The attachment a KPI's numbers last came from. It stays when the KPI is unlinked, so that a later link to another
/// attachment is seen to be another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkStart {
    pub org: Id,
    pub kpi: Id,
    pub unit: Id,
    pub plugin: Id,
    /// How many numbers the KPI had when the link was made: the attachment's are those entered after them.
    pub after: usize,
}

impl LinkStart {
    fn is_of(&self, org: &Id, kpi: &Id) -> bool {
        &self.org == org && &self.kpi == kpi
    }

    fn is_for(&self, link: &KeptSource) -> bool {
        self.unit == link.unit && self.plugin == link.plugin
    }
}

/// Which of the numbers a link's plugin entered are the link's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedFrom {
    /// Those past the KPI's first `n`; `After(0)` is all of them.
    After(usize),
    /// What is kept names another attachment, which a node that stopped between its two writes can leave: none is
    /// counted, since whose they are is not known.
    Nothing,
}

impl LinkStarts {
    /// A link with no start kept is one that stood before the starts were: its earlier numbers are taken as its own.
    pub fn of_link(&self, link: &KeptSource) -> CountedFrom {
        match self.of_kpi(&link.org, &link.kpi) {
            None => CountedFrom::After(0),
            Some(start) if !start.is_for(link) => CountedFrom::Nothing,
            Some(start) => CountedFrom::After(start.after),
        }
    }

    fn of_kpi(&self, org: &Id, kpi: &Id) -> Option<&LinkStart> {
        self.starts.iter().find(|one| one.is_of(org, kpi))
    }

    /// What to keep when the link of `before`'s or `after`'s KPI goes from `before` to `after`, the KPI having
    /// `entries` numbers now.
    pub(super) fn relinked(
        self,
        before: Option<&KeptSource>,
        after: Option<&KeptSource>,
        entries: usize,
    ) -> Self {
        let Some(link) = after.or(before) else {
            return self;
        };
        let (org, kpi) = (&link.org, &link.kpi);
        let started = |link: &KeptSource, after: usize| LinkStart {
            org: link.org.clone(),
            kpi: link.kpi.clone(),
            unit: link.unit.clone(),
            plugin: link.plugin.clone(),
            after,
        };
        // What is kept tells of the link that stands only while it names it: a start is written before its link, and
        // when the link's own write did not come, whose the numbers since then are is not known.
        let known = match (self.of_kpi(org, kpi), before) {
            (Some(kept), Some(before)) if !kept.is_for(before) => Some(started(before, entries)),
            (Some(kept), _) => Some(kept.clone()),
            (None, before) => before.map(|link| started(link, 0)),
        };
        let next = match after {
            Some(after) if !known.as_ref().is_some_and(|one| one.is_for(after)) => {
                Some(started(after, entries))
            }
            _ => known,
        };
        let others = self.starts.into_iter().filter(|one| !one.is_of(org, kpi));
        Self {
            starts: others.chain(next).collect(),
        }
    }
}

#[cfg(test)]
mod tests;
