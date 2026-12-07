//! What `agency device-reset` does, apart from reading its arguments and asking at the terminal: list the devices a reset
//! removes, ask, and only after an answer of yes sign the version (docs/protocol.md, "A person whose every device is
//! lost").
use agency_core::device_reset::{devices_to_reset, reset_member_devices};
use agency_core::{Node, Result};
use agency_proto::org::SignedOrg;
use agency_proto::Id;

/// Lists the devices of `member` in `org` through `say`, asks `is_confirmed` unless `is_asking` is false, and signs the
/// version that removes them. `None` when the answer was no: nothing was signed. A refusal comes before anything is
/// listed or asked.
pub fn reset(
    node: &Node,
    org: &Id,
    member: &Id,
    is_asking: bool,
    is_confirmed: impl FnOnce() -> bool,
    mut say: impl FnMut(String),
) -> Result<Option<SignedOrg>> {
    let devices = devices_to_reset(node, org, member)?;
    say(format!(
        "{member} of org {org} lists {} device(s); each key is revoked and can never sign again:",
        devices.len()
    ));
    for device in &devices {
        say(format!(
            "  {}  {}  (added {})",
            device.pairing_code, device.label, device.added_at
        ));
    }
    if is_asking && !is_confirmed() {
        say("Nothing was removed.".to_owned());
        return Ok(None);
    }
    let doc = reset_member_devices(node, org, member)?;
    say(format!(
        "Removed the devices of {member} from org {org} (version {}). {member} adds a first device with their account key: `agency device-add` on their node.",
        doc.body.version
    ));
    Ok(Some(doc))
}
