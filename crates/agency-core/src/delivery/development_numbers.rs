//! The three numbers of the plugin "development numbers" for one team (docs/protocol.md, "Plugins"): the merges,
//! the median time to ship and the cost per item over the last 7 days. They are the evaluation's own numbers for
//! that window, not a second way of counting: a pull request counts, and ships in the time it took from opened to
//! merged, as in `evaluate`, and an item costs what the evaluation's cost per merged pull request says.
use super::evaluate::{summary_of, Input};

/// The days the plugin looks back over, today included: what a unit's panel says is the last week.
pub const WINDOW_DAYS: u32 = 7;

/// What a team's last 7 days came to. A number the facts do not give is `None`, never 0: a median of no pull
/// request is no time, and a cost over no item is no cost.
#[derive(Clone, Debug, PartialEq)]
pub struct DevelopmentNumbers {
    /// The pull requests merged in the window, reverts included (the items the cost is shared over).
    pub merges: u32,
    /// The median of opened to merged over those, in seconds.
    pub median_seconds_to_ship: Option<u64>,
    /// The tokens' cost over the window, shared over the merged pull requests, in dollars to the cent.
    pub cost_per_item_usd: Option<f64>,
}

/// The team's numbers over the last `WINDOW_DAYS` days. `input.days` is not read: the window is the plugin's own.
/// `is_usage_known` says whether the team's runtime reported its token usage: without it `input.cost_by_day` is empty
/// because nothing was reported, not because nothing was spent, so there is no cost per item (never 0).
pub fn development_numbers(input: &Input, is_usage_known: bool) -> DevelopmentNumbers {
    let week = Input {
        days: WINDOW_DAYS,
        ..*input
    };
    let summary = summary_of(&week);
    let merged = summary.merged;
    DevelopmentNumbers {
        merges: merged.feat
            + merged.fix
            + merged.refactor
            + merged.docs
            + merged.test
            + merged.chore
            + merged.other
            + summary.reverts,
        median_seconds_to_ship: summary.pr_lead_median_seconds,
        cost_per_item_usd: summary.cost_per_merged_pr_usd.filter(|_| is_usage_known),
    }
}
