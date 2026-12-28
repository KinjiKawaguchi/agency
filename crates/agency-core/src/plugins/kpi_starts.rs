//! Since when the numbers of a linked KPI are those of the attachment it is linked to (`kpi-link-starts.json`). A number
//! names the plugin that gave it and no unit, so without this a link moved to another unit's attachment of the same
//! plugin would hand that unit the numbers of the first ("A unit's readings" in docs/protocol.md).
use super::KeptSource;
use agency_proto::{Id, Timestamp};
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
    /// The numbers entered from this time on are the attachment's; without it, all the plugin entered are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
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
pub enum CountedFrom<'a> {
    All,
    Since(&'a Timestamp),
    /// What is kept names another attachment, which a node that stopped between its two writes can leave: none is
    /// counted, since whose they are is not known.
    Nothing,
}

impl LinkStarts {
    pub fn of_link(&self, link: &KeptSource) -> CountedFrom<'_> {
        let kept = self
            .starts
            .iter()
            .find(|one| one.is_of(&link.org, &link.kpi));
        match kept {
            None => CountedFrom::All,
            Some(start) if !start.is_for(link) => CountedFrom::Nothing,
            Some(start) => start
                .since
                .as_ref()
                .map_or(CountedFrom::All, CountedFrom::Since),
        }
    }

    /// What to keep when the link of `before`'s or `after`'s KPI goes from `before` to `after`, at `now`.
    pub(super) fn relinked(
        self,
        before: Option<&KeptSource>,
        after: Option<&KeptSource>,
        now: &Timestamp,
    ) -> Self {
        let Some(link) = after.or(before) else {
            return self;
        };
        let (org, kpi) = (&link.org, &link.kpi);
        let started = |link: &KeptSource, since: Option<Timestamp>| LinkStart {
            org: link.org.clone(),
            kpi: link.kpi.clone(),
            unit: link.unit.clone(),
            plugin: link.plugin.clone(),
            since,
        };
        let known = self
            .starts
            .iter()
            .find(|one| one.is_of(org, kpi))
            .cloned()
            .or_else(|| before.map(|link| started(link, None)));
        let next = match (known, after) {
            (Some(known), Some(after)) if !known.is_for(after) => {
                Some(started(after, Some(now.clone())))
            }
            // A first link: every number the plugin entered for the KPI is this one's, so nothing is kept.
            (known, _) => known,
        };
        let others = self.starts.into_iter().filter(|one| !one.is_of(org, kpi));
        Self {
            starts: others.chain(next).collect(),
        }
    }
}

#[cfg(test)]
mod tests;
