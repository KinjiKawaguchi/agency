//! What a joiner or a member asks for, in words: a join, and a device that is added, removed or renamed. A name that somebody
//! typed stands in quotation marks, so that none reads as another change.
use crate::owner_changes::quoted;
use agency_proto::device::{DeviceChange, DeviceOp};
use agency_proto::invite::JoinRequest;

pub(super) fn joining(body: &JoinRequest) -> String {
    format!("add member {} ({})", body.account, quoted(&body.label))
}

pub(super) fn of_a_device(body: &DeviceChange) -> String {
    let member = &body.account;
    match &body.op {
        DeviceOp::Add { device } => format!("add device {} for {member}", quoted(&device.label)),
        DeviceOp::Remove { device } => format!("remove device {device} of {member}"),
        DeviceOp::Rename { device, label } => {
            format!("rename device {device} of {member} to {}", quoted(label))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::Device;
    use agency_proto::{AccountKey, Id, Timestamp};

    /// A label made like the next change of the same prompt stays inside its quotation marks.
    #[test]
    fn a_label_of_what_is_asked_for_shows_where_it_ends() {
        let label = "Phone for bob, add member eve (\"Eve";
        let shown = r#""Phone for bob, add member eve (\"Eve""#;
        let [acme, bob] = ["acme", "bob"].map(|raw| Id::parse(raw).unwrap());
        let key = AccountKey::from_seed([3; 32]).public();
        let phone = key.device_id();
        let at = Timestamp::parse("2026-12-01T00:00:00Z").unwrap();
        let of = |op: DeviceOp| {
            of_a_device(&DeviceChange {
                org: acme.clone(),
                account: bob.clone(),
                op,
                at: at.clone(),
            })
        };
        let device = Device::new(phone.clone(), label.into(), key.clone(), at.clone());
        assert_eq!(
            of(DeviceOp::Add {
                device: Box::new(device)
            }),
            format!("add device {shown} for bob")
        );
        let rename = DeviceOp::Rename {
            device: phone.clone(),
            label: label.into(),
        };
        assert_eq!(
            of(rename),
            format!("rename device {phone} of bob to {shown}")
        );
        let request = JoinRequest {
            org: acme.clone(),
            code: "code".into(),
            account: bob.clone(),
            label: label.into(),
            public_key: key,
            at: at.to_string(),
        };
        assert_eq!(joining(&request), format!("add member bob ({shown})"));
    }
}
