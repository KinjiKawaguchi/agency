//! What another node says of its funding, read as untrusted: the answer is parsed leniently enough that one bad source
//! does not hide the others, and only what passes the checks here is shown.
use agency_proto::client::{FundingKind, UsageWindow};
use agency_proto::funding::{is_account_value, FundingReading};
use agency_proto::funding_overview::FundingCard;
use agency_proto::org::printable;
use agency_proto::{Id, Timestamp};
use serde::Deserialize;

/// At most this many sources are taken from one node's answer; the rest are not shown.
pub const MAX_SOURCES: usize = 32;
/// A source's label is cut to this many characters.
pub const MAX_LABEL_CHARS: usize = 80;
/// The release a node names in its `about` is cut to this many characters.
pub const MAX_RELEASE_CHARS: usize = 40;
/// A window's `utilization` (a percent) is shown as at most this.
pub const MAX_UTILIZATION: u32 = 1000;

/// A node's answer to `GET /fed/v1/orgs/{org}/funding` as it is parsed here: `NodeFunding`, with each source parsed on
/// its own, so that a source a newer node writes (a kind or a window this node does not know) hides only itself, and
/// each source's `id` and `account` left as text until they are checked.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct PeerFunding {
    pub sources: Vec<Lenient<PeerSource>>,
}

/// One item of a list, parsed on its own: what this node can read, or something else, which is skipped.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Lenient<T> {
    Known(T),
    Other(serde::de::IgnoredAny),
}

impl<T> Lenient<T> {
    pub fn known(self) -> Option<T> {
        match self {
            Self::Known(item) => Some(item),
            Self::Other(_) => None,
        }
    }
}

/// One source of a `PeerFunding`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerSource {
    pub id: String,
    pub label: String,
    pub kind: FundingKind,
    pub windows: Vec<Lenient<UsageWindow>>,
    #[serde(default)]
    pub read_at: Option<Timestamp>,
    #[serde(default)]
    pub account: Option<String>,
}

/// A source to show, and the account value it reports, when it reports one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub card: FundingCard,
    pub account: Option<String>,
}

/// The sources of a peer's answer that may be shown: of its first `MAX_SOURCES`, those this node can read and whose id is
/// an `Id`, each
/// label printable and cut to `MAX_LABEL_CHARS`, and an account only when it is written as `account_for` writes one.
pub fn shown_of_peer(answer: PeerFunding) -> Vec<Shown> {
    let sources = answer.sources.into_iter().take(MAX_SOURCES);
    sources
        .filter_map(Lenient::known)
        .filter_map(shown_source)
        .collect()
}

fn shown_source(source: PeerSource) -> Option<Shown> {
    let id = Id::parse(&source.id).ok()?;
    let account = source.account.filter(|value| is_account_value(value));
    Some(Shown {
        card: FundingCard {
            id,
            label: cut(&printable(&source.label)),
            kind: source.kind,
            windows: shown_windows(source.windows),
            read_at: source.read_at,
            same_as: vec![],
        },
        account,
    })
}

/// The windows of a peer's source that may be shown: those this node can read whose length is their name's, the first
/// of each name (so at most one a name), each with its utilization at most `MAX_UTILIZATION`.
fn shown_windows(windows: Vec<Lenient<UsageWindow>>) -> Vec<UsageWindow> {
    let fitting = windows
        .into_iter()
        .filter_map(Lenient::known)
        .filter(|window| window.length_hours == window.name.length_hours());
    let mut shown: Vec<UsageWindow> = Vec::new();
    for window in fitting {
        if shown.iter().all(|one| one.name != window.name) {
            shown.push(UsageWindow {
                utilization: window.utilization.min(MAX_UTILIZATION),
                ..window
            });
        }
    }
    shown
}

/// The home node's own sources, as `funding_for` gives them for its own key.
pub fn shown_of_home(sources: Vec<FundingReading>) -> Vec<Shown> {
    let shown = sources.into_iter().map(|source| Shown {
        card: FundingCard {
            id: source.id,
            label: source.label,
            kind: source.kind,
            windows: source.windows,
            read_at: source.read_at,
            same_as: vec![],
        },
        account: source.account,
    });
    shown.collect()
}

/// The release a node said it runs, which is its own text: printable and cut to `MAX_RELEASE_CHARS`.
pub fn shown_release(release: &str) -> String {
    printable(release).chars().take(MAX_RELEASE_CHARS).collect()
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_LABEL_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::client::UsageWindowName;
    use serde_json::json;

    const ACCOUNT: &str = "591cc289b6f440ea8f828655ac850633";

    fn source(id: &str, label: &str, account: Option<&str>) -> serde_json::Value {
        json!({"id": id, "label": label, "kind": "subscription", "windows": [], "account": account})
    }

    fn parsed(sources: Vec<serde_json::Value>) -> Vec<Shown> {
        shown_of_peer(serde_json::from_value(json!({ "sources": sources })).unwrap())
    }

    #[test]
    fn a_source_whose_id_is_no_id_is_dropped_and_the_others_stay() {
        let shown = parsed(vec![
            source("Not An Id", "x", None),
            source("claude", "Claude", None),
            source(&"a".repeat(41), "y", None),
        ]);
        let ids: Vec<&str> = shown.iter().map(|one| one.card.id.as_str()).collect();
        assert_eq!(ids, ["claude"]);
    }

    #[test]
    fn a_label_is_printable_and_cut() {
        let long = format!("Max\u{202e}{}", "x".repeat(200));
        let shown = parsed(vec![source("claude", &long, None)]);
        let label = &shown[0].card.label;
        assert!(label.starts_with("Max?"), "{label}");
        assert_eq!(label.chars().count(), MAX_LABEL_CHARS);
    }

    #[test]
    fn an_account_is_taken_only_as_account_for_writes_it() {
        let shown = parsed(vec![
            source("a", "a", Some(ACCOUNT)),
            source("b", "b", Some(&ACCOUNT.to_uppercase())),
            source("c", "c", Some("me@example.com")),
        ]);
        let accounts: Vec<Option<&str>> = shown.iter().map(|one| one.account.as_deref()).collect();
        assert_eq!(accounts, [Some(ACCOUNT), None, None]);
    }

    fn window(name: &str, length_hours: u32, utilization: u32) -> serde_json::Value {
        json!({"name": name, "lengthHours": length_hours, "utilization": utilization, "resetsAt": "2026-11-24T15:00:00Z"})
    }

    #[test]
    fn a_source_shows_one_window_a_name_of_its_names_length_and_a_capped_utilization() {
        let mut many = vec![window("fiveHour", 999, 1)];
        many.extend((0..100).map(|at| {
            window(
                if at % 2 == 0 { "fiveHour" } else { "sevenDay" },
                if at % 2 == 0 { 5 } else { 168 },
                at,
            )
        }));
        many.push(window("sevenDay", 168, 5_000_000));
        let mut sent = source("claude", "Claude", None);
        sent["windows"] = json!(many);
        let shown = &parsed(vec![sent])[0].card.windows;
        let seen: Vec<(UsageWindowName, u32, u32)> = shown
            .iter()
            .map(|one| (one.name, one.length_hours, one.utilization))
            .collect();
        assert_eq!(
            seen,
            [
                (UsageWindowName::FiveHour, 5, 0),
                (UsageWindowName::SevenDay, 168, 1)
            ],
            "the window of the wrong length is dropped, and only the first of each name stays"
        );
        let mut huge = source("claude", "Claude", None);
        huge["windows"] = json!([window("sevenDay", 168, 5_000_000)]);
        assert_eq!(
            parsed(vec![huge])[0].card.windows[0].utilization,
            MAX_UTILIZATION
        );
    }

    #[test]
    fn a_source_of_a_kind_this_node_does_not_know_hides_only_itself() {
        let mut newer = source("credits", "Credits", None);
        newer["kind"] = json!("credits");
        let shown = parsed(vec![newer, source("claude", "Claude", None)]);
        let ids: Vec<&str> = shown.iter().map(|one| one.card.id.as_str()).collect();
        assert_eq!(ids, ["claude"]);
    }

    #[test]
    fn a_window_this_node_does_not_know_hides_only_itself() {
        let mut sent = source("claude", "Claude", None);
        sent["windows"] = json!([window("oneMonth", 720, 3), window("fiveHour", 5, 40)]);
        let shown = &parsed(vec![sent])[0].card.windows;
        assert_eq!(shown.len(), 1);
        assert_eq!(
            (shown[0].name, shown[0].utilization),
            (UsageWindowName::FiveHour, 40)
        );
    }

    #[test]
    fn the_cap_of_sources_counts_those_this_node_cannot_read() {
        let mut sent: Vec<serde_json::Value> = (0..MAX_SOURCES)
            .map(|at| {
                let mut newer = source(&format!("n{at}"), "n", None);
                newer["kind"] = json!("credits");
                newer
            })
            .collect();
        sent.push(source("claude", "Claude", None));
        assert!(
            parsed(sent).is_empty(),
            "the source past the cap is not read"
        );
    }

    #[test]
    fn a_release_is_printable_and_cut() {
        let release = shown_release(&format!("0.6.0\u{200b}{}", "9".repeat(100)));
        assert!(release.starts_with("0.6.0?"), "{release}");
        assert_eq!(release.chars().count(), MAX_RELEASE_CHARS);
    }

    #[test]
    fn at_most_the_cap_of_sources_is_taken() {
        let many = (0..MAX_SOURCES + 5).map(|at| source(&format!("s{at}"), "s", None));
        assert_eq!(parsed(many.collect()).len(), MAX_SOURCES);
    }
}
