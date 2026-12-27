//! Every term of a delegation, taken apart whole, for a reader that must pass over none of them.
use super::AgentDelegation;
use crate::ids::Id;
use crate::keys::PublicKey;

/// What a delegation gives and where it stops: every field of it but the unit and the agent it is for. Not
/// `non_exhaustive`: a reader takes it apart without `..`, so a term added to the delegation does not compile until
/// that reader has it too.
pub struct DelegationTerms<'a> {
    pub public_key: &'a PublicKey,
    pub under: Option<&'a Id>,
    pub whole_subtree: bool,
    pub units: &'a [Id],
    pub agents: &'a [Id],
    pub externals: &'a [Id],
    pub until: Option<&'a str>,
    pub weekly_budget_ceiling_usd: u32,
    pub per_hour: Option<u32>,
    pub per_day: Option<u32>,
    pub removals_per_version: Option<u32>,
    pub removals_per_hour: Option<u32>,
}

impl AgentDelegation {
    /// The terms of this delegation, each of them.
    pub fn terms(&self) -> DelegationTerms<'_> {
        let Self {
            unit: _,
            agent: _,
            public_key,
            under,
            whole_subtree,
            units,
            agents,
            externals,
            until,
            weekly_budget_ceiling_usd,
            per_hour,
            per_day,
            removals_per_version,
            removals_per_hour,
        } = self;
        DelegationTerms {
            public_key,
            under: under.as_ref(),
            whole_subtree: *whole_subtree,
            units,
            agents,
            externals,
            until: until.as_deref(),
            weekly_budget_ceiling_usd: *weekly_budget_ceiling_usd,
            per_hour: *per_hour,
            per_day: *per_day,
            removals_per_version: *removals_per_version,
            removals_per_hour: *removals_per_hour,
        }
    }
}
