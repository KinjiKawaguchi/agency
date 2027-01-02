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

#[cfg(test)]
mod tests {
    use super::super::{PendingRootChange, RootChange};
    use agency_proto::{AccountKey, Id, OrgDefinition};
    use serde_json::json;

    const AT: &str = "2026-12-21T00:00:00Z";

    /// An org with the seat `designer` of the unit `dev`.
    fn org() -> OrgDefinition {
        let key = AccountKey::from_seed([1; 32]).public();
        serde_json::from_value(json!({
            "org": "acme", "label": "Acme", "version": 1, "prev": null, "at": AT,
            "root": { "account": "alice", "publicKey": key },
            "people": [{ "id": "alice", "label": "Alice", "account": "alice", "publicKey": key, "role": "member" }],
            "shape": 2,
            "units": [{ "id": "dev", "label": "Dev" }],
            "seats": [{ "id": "designer", "label": "Designer", "unit": "dev" }],
        }))
        .unwrap()
    }

    fn claim(device_label: &str) -> PendingRootChange {
        let device = json!({
            "id": "d-1", "label": device_label, "addedAt": AT,
            "publicKey": AccountKey::from_seed([2; 32]).public(),
        });
        PendingRootChange {
            id: "h".repeat(43),
            org: Id::parse("acme").unwrap(),
            received_at: AT.to_owned(),
            order: 1,
            change: RootChange::ClaimSeat {
                seat: Id::parse("designer").unwrap(),
                seat_label: "Designer".to_owned(),
                device: Box::new(serde_json::from_value(device).unwrap()),
            },
            signed_version: None,
            signing: None,
            approvals: vec![],
        }
    }

    /// The label is the claimant's: one made like the next words shows where it ends, in the words of the prompt and in
    /// those of a seat that the org no longer lists.
    #[test]
    fn the_label_of_a_claiming_device_shows_where_it_ends() {
        let held = claim("Phone (d-9); add member mallory (\"Mallory");
        let label = r#""Phone (d-9); add member mallory (\"Mallory""#;
        let place = r#"host seat designer ("Designer") as a member"#;
        let prompt = held.named(&org());
        let begins = format!(r#"{place} of dev ("Dev"), with device {label} (d-1) (pairing code "#);
        assert!(prompt.starts_with(&begins), "{prompt}");
        assert_eq!(held.what(), format!("{place}, with device {label} (d-1)"));
    }
}
