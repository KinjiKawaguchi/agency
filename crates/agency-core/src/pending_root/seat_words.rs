use agency_proto::{Id, OrgDefinition};

/// Names a seat and the unit whoever takes it joins. The caller supplies how the labels are displayed.
pub(crate) fn seat_words(
    current: &OrgDefinition,
    seat: &Id,
    label_words: impl Fn(&str) -> String,
) -> Option<String> {
    let listed = current.seats.iter().find(|one| &one.id == seat)?;
    let unit = current.seat_unit(listed).map(|id| {
        let label = current.units().find(|one| one.id == id);
        let label = label.map_or_else(String::new, |one| format!(" ({})", label_words(&one.label)));
        format!(" of {id}{label}")
    });
    Some(format!(
        "seat {seat} ({}) as a member{}",
        label_words(&listed.label),
        unit.unwrap_or_default()
    ))
}
