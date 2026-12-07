//! The root's reset of a person's devices (docs/protocol.md, "A person whose every device is lost"), on the root's node:
//! one version signed by the root key without any device of the member and with their keys revoked, so that the person
//! adds a first device again with their account key. The rule over the definition is `agency_proto::reset_devices`;
//! this module is who may ask for it and what the answer is.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{amend, is_root, load};
use agency_proto::org::{printable, SignedOrg};
use agency_proto::{reset_devices, Id, ResetRefusal};

/// A device a reset removes, as the terminal lists it for the owner to check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceToReset {
    pub id: Id,
    pub label: String,
    pub pairing_code: String,
    pub added_at: String,
}

fn refused(refusal: ResetRefusal) -> Error {
    let kind = match refusal {
        ResetRefusal::NotAMember => ErrorKind::NotFound,
        ResetRefusal::Hosted | ResetRefusal::NoDevice => ErrorKind::Conflict,
        ResetRefusal::Invalid(_) => ErrorKind::BadRequest,
    };
    Error::new(kind, refusal.to_string())
}

/// The devices `member` lists in `org`, which a reset would remove: refused as the reset is (a node that does not hold
/// the root key, an account that is no member, a hosted member, a member with no device). Reads only.
pub fn devices_to_reset(node: &Node, org: &Id, member: &Id) -> Result<Vec<DeviceToReset>> {
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(not_the_root(org));
    }
    reset_devices(&current.body, member).map_err(refused)?;
    let person = current
        .body
        .people
        .iter()
        .find(|person| &person.id == member)
        .ok_or_else(|| refused(ResetRefusal::NotAMember))?;
    Ok(person
        .devices
        .iter()
        .map(|device| DeviceToReset {
            id: device.id.clone(),
            label: printable(&device.label),
            pairing_code: device.public_key.pairing_code(),
            added_at: device.added_at.to_string(),
        })
        .collect())
}

/// Signs the next version of `org` without any device of `member` and with their keys revoked. Only the root key signs
/// it, with the presence its setting asks: no device key and no account key of anyone takes part. Refused as
/// `devices_to_reset` is.
pub fn reset_member_devices(node: &Node, org: &Id, member: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        *body = reset_devices(body, member).map_err(refused)?;
        Ok(())
    })
}

fn not_the_root(org: &Id) -> Error {
    Error::new(
        ErrorKind::Forbidden,
        format!("this node does not hold the root key of org {org}"),
    )
}
