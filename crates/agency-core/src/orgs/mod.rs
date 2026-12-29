//! Org definitions. The node with the root key signs each new version and sends it, through the outbox,
//! to the nodes of the org's teams. Other nodes accept only the next version of the one they have, or a
//! first copy signed by a root key they trust.

mod forget;
mod lifecycle;
mod origins;
mod placement;
mod publish;
mod receive;
mod sign;

pub use forget::{forget, still_used, Forgotten, KeyArchived};
pub use lifecycle::{add_team, amend, create, move_team, rotate_root};
pub(crate) use lifecycle::{
    amend_signed_by, amend_with_held, hold_versions, refuse_next_version, VersionsHeld,
};
pub(crate) use origins::refuse_new_local_origins;
pub use placement::{
    addressees_that_sign_nothing, misplaced_teams, teams_owned_by_node_accounts,
    unknown_addressees, Misplaced, UnknownAddressee,
};
pub(crate) use publish::publish;
pub use receive::{
    catch_up, definition_code, read_definition, read_versions, receive, receive_posted,
    recovery_takes_effect, INVITE_CODE_IN_QUERY_UNTIL, VERSIONS_ANSWER_BYTES, VERSIONS_PER_ANSWER,
};
pub(crate) use sign::{
    identities, refuse_departed_proof_key, refuse_new_hidden_labels, refuse_new_reserved_ids,
    refuse_to_sign, sign, sign_by,
};
pub use sign::{is_root, MAX_VERSION_BYTES};

use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::org::SignedOrg;
use agency_proto::Id;

pub(crate) fn load(node: &Node, org: &Id) -> Result<SignedOrg> {
    node.store()
        .load_org(org)?
        .ok_or_else(|| Error::not_found(format!("no definition of org {org}")))
}
