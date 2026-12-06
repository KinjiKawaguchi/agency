//! Where each window of the overview is going, worked out when the overview is answered (docs/protocol.md, "Where a
//! window is going"): the home node says it for its own windows and for another node's, by its own clock, so that a
//! client draws the status and holds no cut of its own. What another node sent in a window's `forecast` is dropped: it
//! is the home node's word that is given.
use crate::funding_window::forecast_window;
use agency_proto::client::UsageWindow;
use agency_proto::clock::OffsetDateTime;
use agency_proto::funding_overview::{
    FundingCard, FundingOverview, NodeFundingEntry, NodeFundingState,
};

/// `overview`, with the forecast of every window of every source at `now`.
pub(super) fn with_forecasts(overview: FundingOverview, now: OffsetDateTime) -> FundingOverview {
    let nodes = overview
        .nodes
        .into_iter()
        .map(|entry| NodeFundingEntry {
            state: forecasted(entry.state, now),
            ..entry
        })
        .collect();
    FundingOverview { nodes }
}

fn forecasted(state: NodeFundingState, now: OffsetDateTime) -> NodeFundingState {
    match state {
        NodeFundingState::Read { sources } => NodeFundingState::Read {
            sources: sources
                .into_iter()
                .map(|card| FundingCard {
                    windows: card
                        .windows
                        .into_iter()
                        .map(|window| UsageWindow {
                            forecast: forecast_window(&window, now),
                            ..window
                        })
                        .collect(),
                    ..card
                })
                .collect(),
        },
        other => other,
    }
}
