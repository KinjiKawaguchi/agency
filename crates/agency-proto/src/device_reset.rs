//! The root's reset of a person's devices (docs/protocol.md, "A person whose every device is lost"): the definition
//! without the member's devices and with their keys revoked, so that the person is where a new member starts and adds
//! a first device with their account key. It only removes: no key goes into any device list, and no other member is
//! touched.
use crate::ids::Id;
use crate::org::OrgDefinition;
use std::fmt;

/// Why a member's devices are not reset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResetRefusal {
    /// The org has no such member.
    NotAMember,
    /// The member is hosted by the root's node and has no account key: nothing could add its first device after.
    Hosted,
    /// The member lists no device: there is nothing to remove, and the account key adds the first.
    NoDevice,
    /// The definition that would result is not one nodes take.
    Invalid(String),
}

impl fmt::Display for ResetRefusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAMember => out.write_str("the account is not a member of the org"),
            Self::Hosted => out.write_str(
                "a hosted member has no account key to add a first device with: turn it into a seat (`agency guest-remove --to-seat`) and give the person a claim link",
            ),
            Self::NoDevice => out.write_str(
                "no device to remove: the person adds their first device with their account key",
            ),
            Self::Invalid(why) => out.write_str(why),
        }
    }
}

/// `current` with every device of `member` removed and each of their keys added to `revoked` (one already there is not
/// added twice). Nothing else of the member, and nothing of any other member, changes.
pub fn reset_devices(current: &OrgDefinition, member: &Id) -> Result<OrgDefinition, ResetRefusal> {
    let mut next = current.clone();
    let person = next
        .people
        .iter_mut()
        .find(|person| &person.id == member)
        .ok_or(ResetRefusal::NotAMember)?;
    if person.is_hosted() {
        return Err(ResetRefusal::Hosted);
    }
    if person.devices.is_empty() {
        return Err(ResetRefusal::NoDevice);
    }
    let removed = std::mem::take(&mut person.devices);
    for device in removed {
        if !next.revoked.contains(&device.public_key) {
            next.revoked.push(device.public_key);
        }
    }
    next.validate().map_err(ResetRefusal::Invalid)?;
    Ok(next)
}
