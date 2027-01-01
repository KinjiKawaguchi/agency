//! TeamViews: served for the teams this node hosts, and kept as replicas for teams on other nodes.
mod addressing;
mod parties;
mod refresh;
mod replica;
mod served;

pub use addressing::{
    addressed_party, answerer_view, answerers, is_addressed_to, mine, remote_addressed_party,
    viewer_name, waiting_on_viewer, Reader,
};
pub use parties::{
    agents_in_reach, entries_of, join_agents, join_hosted, join_replica, known_person_parties,
    person_parties, unshared, unshared_persons, with_absent, AgentJoin,
};
pub(crate) use refresh::reads_teams;
pub use refresh::{refresh, refresh_now, waiting_lines, READS_AT_ONCE};
pub use replica::{LastRead, Replica};
pub use served::{check_view, hosted_view, left_out_line, LeftOutSaid};
pub(crate) use served::{
    reads_full_view, runtime_view, runtime_view_with_team_turn, runtime_view_within,
};
