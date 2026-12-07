//! Device keys: the keys a person's clients hold, and the only keys that sign decisions. A device is added,
//! removed or renamed by a signed device change (kind `device`), which the org's root node writes into the next
//! org definition version.
use crate::envelope::{is_fresh_at, Envelope};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::{label_ok_to_write, Custody, Device, OrgDefinition, Person};
use crate::signed::{Kind, Signed};
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A change to one person's devices, signed by that person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceChange {
    pub org: Id,
    /// The person's account.
    pub account: Id,
    #[serde(flatten)]
    #[ts(flatten)]
    pub op: DeviceOp,
    pub at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceOp {
    Add {
        device: Box<Device>,
    },
    /// Removes the device and revokes its key.
    Remove {
        device: Id,
    },
    /// Gives the device a new label and changes nothing else of it: its key, its custody and the time it was
    /// added stay, and no key is revoked.
    Rename {
        device: Id,
        label: String,
    },
}

/// What a person is told when no device of theirs signed a change they sent: the way back when none of them can sign any
/// more (docs/protocol.md, "A person whose every device is lost").
pub const NO_LISTED_DEVICE_SIGNED: &str = "not signed by one of the person's devices; if none of them can sign any more, the org's owner resets them (`agency device-reset` on the root's node) and a first device is then added with the account key";

/// The key a device change must be signed with. The account key signs only while the person has no
/// devices, which leaves only adding the first one; after that, only their devices sign changes.
fn change_key<'a>(person: &'a Person, signer: &Id) -> Result<&'a PublicKey, String> {
    if person.devices.is_empty() {
        // A hosted member has no account key: its first device comes with its claim, signed by the root.
        if let (true, Some(key)) = (signer == &person.account, &person.public_key) {
            return Ok(key);
        }
        return Err(
            "a person without devices adds their first device with their account key".into(),
        );
    }
    person
        .devices
        .iter()
        .find(|device| &device.id == signer)
        .map(|device| &device.public_key)
        .ok_or_else(|| NO_LISTED_DEVICE_SIGNED.into())
}

/// The key a device change must be signed with, when the definition lists its org and member: the
/// member's account key for their first device, otherwise the device named by `signer`.
pub fn device_change_key<'a>(
    current: &'a OrgDefinition,
    signed: &Signed<DeviceChange>,
) -> Option<&'a PublicKey> {
    if signed.body.org != current.org {
        return None;
    }
    let person = current.member(&signed.body.account)?;
    change_key(person, &signed.signer).ok()
}

/// Checks a signed device change against the current definition: its org and person, who signed it,
/// that it is fresh, that an added device's id is its key's pairing code, and that the result is a well-formed
/// definition. Returns the changed definition's
/// contents; the root node makes it the next version.
pub fn check_device_change(
    current: &OrgDefinition,
    signed: &Signed<DeviceChange>,
    now: time::OffsetDateTime,
) -> Result<OrgDefinition, String> {
    let change = &signed.body;
    if change.org != current.org {
        return Err("the device change is for another org".into());
    }
    let person = current
        .member(&change.account)
        .ok_or("the account is not a member of the org")?;
    let key = change_key(person, &signed.signer)?;
    if !signed.verify(Kind::Device, key) {
        return Err("the signature of the device change does not match".into());
    }
    if !is_fresh_at(change.at.as_str(), now) {
        return Err("the device change is too old or too far ahead".into());
    }
    if !names_its_key(&change.op) {
        return Err("the added device's id is not its key's pairing code".into());
    }
    let changed = apply(current, change)?;
    changed.validate()?;
    Ok(changed)
}

/// Whether an add names its device by its key's pairing code (`PublicKey::device_id`), as the person compares it. Only
/// a new change is checked: a version already signed that lists a device under another id stays valid, and that device
/// can still be removed or renamed. A remove and a rename name no new key.
fn names_its_key(op: &DeviceOp) -> bool {
    match op {
        DeviceOp::Add { device } => device.id == device.public_key.device_id(),
        DeviceOp::Remove { .. } | DeviceOp::Rename { .. } => true,
    }
}

/// Where the key that signed a device change is kept: the account key (a file, for a person's first device) or the
/// listed device named by `signer`. `None` when neither signed it.
fn signer_custody(person: &Person, signer: &Id) -> Option<Custody> {
    if person.devices.is_empty() {
        return (signer == &person.account).then_some(Custody::File);
    }
    person
        .devices
        .iter()
        .find(|device| &device.id == signer)
        .map(Device::custody)
}

/// Why a device change must wait for the root's presence, whatever the root key's own setting, or `None` when it need
/// not (docs/protocol.md, "Devices", key custody). A change adds or removes a key held apart from files without the
/// root's presence only when the key that signed it is kept at least as well as the key it adds or removes: hardware
/// above browser (whose profile the machine's OS user can read) above file. So a file (the account key, the CLI
/// device) adds or removes only files on its own, and a browser key can neither add a "hardware" key that is really a
/// file nor take the owner's phone away. A device that states no custody counts as a file. The owner's first phone is
/// added this way: its add is signed by the account key and held for the root.
pub fn custody_needs_presence(
    current: &OrgDefinition,
    signed: &Signed<DeviceChange>,
) -> Option<&'static str> {
    let change = &signed.body;
    let person = current.member(&change.account)?;
    let signer = signer_custody(person, &signed.signer).unwrap_or(Custody::File);
    let target = match &change.op {
        DeviceOp::Add { device } => device.custody(),
        DeviceOp::Remove { device } | DeviceOp::Rename { device, .. } => person
            .devices
            .iter()
            .find(|listed| &listed.id == device)
            .map_or(Custody::File, Device::custody),
    };
    if !target.is_held_apart() || signer.rank() >= target.rank() {
        return None;
    }
    Some(match change.op {
        DeviceOp::Add { .. } => "it adds a key kept better than the key that signed it",
        DeviceOp::Remove { .. } => "it removes a key kept better than the key that signed it",
        DeviceOp::Rename { .. } => "it renames a key kept better than the key that signed it",
    })
}

/// The definition with the change applied. A removed device's key is revoked, so it can never sign again. A rename
/// changes the label of one of the person's own devices and nothing else, and only to a label a node may write.
fn apply(current: &OrgDefinition, change: &DeviceChange) -> Result<OrgDefinition, String> {
    let mut next = current.clone();
    let person = next
        .people
        .iter_mut()
        .find(|person| person.account == change.account)
        .ok_or("the account is not a member of the org")?;
    match &change.op {
        DeviceOp::Add { device } => person.devices.push(Device::clone(device)),
        DeviceOp::Remove { device } => {
            let index = person
                .devices
                .iter()
                .position(|one| &one.id == device)
                .ok_or_else(|| format!("no device {device}"))?;
            let removed = person.devices.remove(index);
            next.revoked.push(removed.public_key);
        }
        DeviceOp::Rename { device, label } => {
            if !label_ok_to_write(label) {
                return Err("the label is not one a device may have".into());
            }
            let listed = person
                .devices
                .iter_mut()
                .find(|one| &one.id == device)
                .ok_or_else(|| format!("no device {device}"))?;
            if &listed.label == label {
                return Err(format!("the device {device} already has this label"));
            }
            listed.label.clone_from(label);
        }
    }
    Ok(next)
}

/// The member an envelope names (its account) and the key of the device it names (its `signer`), when
/// the definition lists both. An account key is never one of them.
pub fn envelope_key<'a>(
    definition: &'a OrgDefinition,
    signed: &Signed<Envelope>,
) -> Option<(&'a Person, &'a PublicKey)> {
    definition
        .device(&signed.body.account, &signed.signer)
        .map(|(person, device)| (person, &device.public_key))
}

/// The member who decided: the envelope's account, signed with one of that member's devices (named by
/// `signer`). An account key never signs a decision.
pub fn envelope_signer<'a>(
    definition: &'a OrgDefinition,
    signed: &Signed<Envelope>,
) -> Result<&'a Person, String> {
    let (person, key) =
        envelope_key(definition, signed).ok_or("not signed by a device of a member of the org")?;
    if !signed.verify(Kind::Envelope, key) {
        return Err("the signature of the envelope does not match".into());
    }
    Ok(person)
}
