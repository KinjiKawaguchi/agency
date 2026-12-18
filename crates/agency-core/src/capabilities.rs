//! The root's check before it signs an org version that uses a field older nodes refuse (docs/compatibility.md,
//! "Signed data"). A node refuses a definition with a field it does not know, so a version that carries a
//! new field must not be written until every node that reads it lists the capability for it. The check reads
//! only what this node has kept of its peers (`peer_about`): signing never waits for the network.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::peer_about::{peer_origins, peers_of, PeerAbout};
use agency_proto::about::{About, Capability};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::OrgDefinition;
use std::collections::BTreeSet;

/// How old a peer's answer may be and still count. An older one counts as no answer: the peer may have been
/// replaced since.
pub const MAX_AGE: Duration = Duration::days(3);

/// What `origin` last said about itself, when that is an answer that counts: it was read, it answered, and
/// the answer is not older than `MAX_AGE`. Otherwise why it does not count.
pub(crate) fn recent_about<'a>(
    origin: &str,
    kept: Option<&'a PeerAbout>,
    now: OffsetDateTime,
) -> std::result::Result<&'a About, String> {
    let Some(kept) = kept else {
        return Err(format!("{origin} has not been read yet"));
    };
    let Some(about) = &kept.about else {
        let why = kept.error.as_deref().unwrap_or("no answer");
        return Err(format!("{origin} has not answered ({why})"));
    };
    let age = kept
        .read_at
        .as_deref()
        .and_then(clock::parse)
        .map(|at| now - at);
    if age.is_none_or(|age| age > MAX_AGE) {
        let why = kept.error.as_deref().unwrap_or("it was not read again");
        return Err(format!(
            "{origin} was last read more than {} days ago ({why})",
            MAX_AGE.whole_days()
        ));
    }
    Ok(about)
}

/// Why `origin` may not be relied on for `needed`, or `None` when it lists them all in a recent answer.
fn gap(
    origin: &str,
    kept: Option<&PeerAbout>,
    needed: &BTreeSet<Capability>,
    now: OffsetDateTime,
) -> Option<String> {
    let about = match recent_about(origin, kept, now) {
        Ok(about) => about,
        Err(why) => return Some(why),
    };
    let missing: Vec<&str> = needed
        .iter()
        .filter(|one| !about.lists(**one))
        .map(|one| one.name())
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "{origin} does not list {} (it runs release {})",
            missing.join(", "),
            about.node
        )
    })
}

/// Refuses a version, before it is signed, when a node of the org (the nodes of the new version's teams that
/// do not run here) does not list a capability it must read: for a node already in the org, those the new
/// version uses and the current one does not use yet (a node that cannot read a field the current version
/// already carries refuses the current version already, and refusing every later one would not help it); for a
/// node the version **brings into** the org, everything the new version uses, since it will refuse every
/// version from the start. Taking a lagging node's teams out of the org leaves it out of the check.
pub(crate) fn check_before_signing(
    node: &Node,
    current: &OrgDefinition,
    next: &OrgDefinition,
) -> Result<()> {
    check_before_signing_with(node, current, next, &BTreeSet::new())
}

/// `check_before_signing`, with `rules` counted as newly used: capabilities of a rule of the difference between the
/// two versions, which no single version carries, so that every node of the org must list them.
pub(crate) fn check_before_signing_with(
    node: &Node,
    current: &OrgDefinition,
    next: &OrgDefinition,
    rules: &BTreeSet<Capability>,
) -> Result<()> {
    let mut used = Capability::used_by(next);
    used.extend(rules.iter().copied());
    if used.is_empty() {
        return Ok(());
    }
    let already = Capability::used_by(current);
    let newly: BTreeSet<Capability> = used
        .iter()
        .filter(|one| rules.contains(one) || !already.contains(one))
        .copied()
        .collect();
    let in_the_org = peer_origins(node, current);
    let kept = peers_of(node, &next.org)?;
    let now = node.now();
    let mut behind: Vec<String> = vec![];
    let mut missing: BTreeSet<Capability> = BTreeSet::new();
    for origin in peer_origins(node, next) {
        let is_new = !in_the_org.contains(&origin);
        let needed = if is_new { &used } else { &newly };
        if needed.is_empty() {
            continue;
        }
        if let Some(why) = gap(&origin, kept.get(&origin), needed, now) {
            let label = if is_new { " (new to the org)" } else { "" };
            behind.push(format!("{}{label}", why));
            missing.extend(needed.iter().copied());
        }
    }
    if behind.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = missing.iter().map(|one| one.name()).collect();
    Err(Error::new(
        ErrorKind::Conflict,
        format!(
            "cannot sign a version that uses {}, which older nodes refuse: {}. Update those nodes, then read them again (`agency sync`; adding or moving a team reads the new node itself)",
            names.join(", "),
            behind.join("; ")
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::about::About;

    const NOW: &str = "2026-11-24T12:00:00Z";
    const ORIGIN: &str = "https://b.example";

    fn at(raw: &str) -> OffsetDateTime {
        clock::parse(raw).unwrap()
    }

    fn needed() -> BTreeSet<Capability> {
        BTreeSet::from([Capability::OrgPlan, Capability::OrgKpis])
    }

    fn read(about: About, read_at: &str) -> PeerAbout {
        PeerAbout {
            about: Some(about),
            read_at: Some(read_at.into()),
            tried_at: read_at.into(),
            ..PeerAbout::default()
        }
    }

    fn without(name: &str) -> About {
        let mut about = About::of_release("0.3.0");
        about.capabilities.retain(|one| one != name);
        about
    }

    fn gap_of(kept: Option<&PeerAbout>) -> Option<String> {
        gap(ORIGIN, kept, &needed(), at(NOW))
    }

    #[test]
    fn a_node_that_lists_everything_in_a_recent_answer_is_not_behind() {
        let kept = read(About::of_release("0.3.0"), "2026-11-24T11:00:00Z");
        assert_eq!(gap_of(Some(&kept)), None);
    }

    #[test]
    fn a_node_is_behind_for_exactly_the_capabilities_it_lacks_and_is_named_with_its_release() {
        let kept = read(without("orgKpis"), NOW);
        let said = gap_of(Some(&kept)).unwrap();
        assert!(
            said.contains(ORIGIN) && said.contains("orgKpis") && said.contains("0.3.0"),
            "{said}"
        );
        assert!(!said.contains("orgPlan"), "it lists the plan: {said}");
        let lacks_what_is_not_needed = read(without("webPush"), NOW);
        assert_eq!(gap_of(Some(&lacks_what_is_not_needed)), None);
    }

    #[test]
    fn a_node_never_read_or_that_never_answered_is_behind() {
        assert!(gap_of(None).unwrap().contains("has not been read"));
        let failed = PeerAbout {
            error: Some("unreachable".into()),
            tried_at: NOW.into(),
            ..PeerAbout::default()
        };
        assert!(gap_of(Some(&failed)).unwrap().contains("unreachable"));
    }

    #[test]
    fn an_answer_older_than_three_days_counts_as_no_answer() {
        let recent = read(About::of_release("0.3.0"), "2026-11-21T12:00:00Z");
        assert_eq!(
            gap_of(Some(&recent)),
            None,
            "exactly three days is still recent"
        );
        let old = read(About::of_release("0.3.0"), "2026-11-21T11:59:59Z");
        assert!(gap_of(Some(&old)).unwrap().contains("more than 3 days"));
        let failing = PeerAbout {
            error: Some("unreachable".into()),
            ..old
        };
        assert!(
            gap_of(Some(&failing)).unwrap().contains("unreachable"),
            "and says why it is not newer"
        );
        let timeless = PeerAbout {
            read_at: None,
            ..read(About::of_release("0.3.0"), NOW)
        };
        assert!(
            gap_of(Some(&timeless)).is_some(),
            "an answer with no time is not recent"
        );
    }
}
