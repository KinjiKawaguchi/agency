use agency_proto::{
    org::{printable, Device},
    Id, OrgDefinition,
};

pub(crate) fn quoted_label(label: &str) -> String {
    serde_json::Value::String(printable(label)).to_string()
}

pub(super) fn unplaced_claim(seat: &Id, label: &str, device: &Device) -> String {
    format!(
        "host seat {seat} ({}) as a member, with device {} ({})",
        quoted_label(label),
        quoted_label(&device.label),
        device.id
    )
}

/// Names a seat and the unit whoever takes it joins.
pub(crate) fn seat_words(current: &OrgDefinition, seat: &Id) -> Option<String> {
    let listed = current.seats.iter().find(|one| &one.id == seat)?;
    let unit = current.seat_unit(listed).map(|id| {
        let label = current.units().find(|one| one.id == id);
        let label = label.map_or_else(String::new, |one| {
            format!(" ({})", quoted_label(&one.label))
        });
        format!(" of {id}{label}")
    });
    Some(format!(
        "seat {seat} ({}) as a member{}",
        quoted_label(&listed.label),
        unit.unwrap_or_default()
    ))
}
