//! Which sources report the same account (`FundingCard::same_as`), worked out on the home node from the values each node
//! keyed for this account. It is the nodes' word: nothing here acts on it.
use super::peer_words::Shown;
use agency_proto::funding_overview::{FundingCard, SameSource};

/// The sources of each node, keyed by the node's origin.
pub type NodeSources = (String, Vec<Shown>);

/// Each node's cards with `same_as` filled: a source that reports an account lists every other source, on any node
/// and on its own, that reports the same value. A source without a value is never the same as another.
pub fn with_same_as(nodes: Vec<NodeSources>) -> Vec<(String, Vec<FundingCard>)> {
    let reported: Vec<(SameSource, String)> = nodes
        .iter()
        .flat_map(|(origin, sources)| {
            sources.iter().filter_map(move |shown| {
                let account = shown.account.clone()?;
                let source = SameSource {
                    origin: origin.clone(),
                    source: shown.card.id.clone(),
                };
                Some((source, account))
            })
        })
        .collect();
    let cards_of = |origin: &str, sources: Vec<Shown>| -> Vec<FundingCard> {
        let card = |shown: Shown| {
            let this = SameSource {
                origin: origin.to_owned(),
                source: shown.card.id.clone(),
            };
            let mut same_as: Vec<SameSource> = match &shown.account {
                None => vec![],
                Some(account) => reported
                    .iter()
                    .filter(|(other, value)| value == account && other != &this)
                    .map(|(other, _)| other.clone())
                    .collect(),
            };
            same_as.sort();
            same_as.dedup();
            FundingCard {
                same_as,
                ..shown.card
            }
        };
        sources.into_iter().map(card).collect()
    };
    nodes
        .into_iter()
        .map(|(origin, sources)| {
            let cards = cards_of(&origin, sources);
            (origin, cards)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::client::FundingKind;
    use agency_proto::Id;

    fn shown(id: &str, account: Option<&str>) -> Shown {
        Shown {
            card: FundingCard {
                id: Id::parse(id).unwrap(),
                label: id.to_owned(),
                kind: FundingKind::Subscription,
                windows: vec![],
                read_at: None,
                same_as: vec![],
            },
            account: account.map(str::to_owned),
        }
    }

    fn same(origin: &str, source: &str) -> SameSource {
        SameSource {
            origin: origin.to_owned(),
            source: Id::parse(source).unwrap(),
        }
    }

    #[test]
    fn a_pair_is_listed_on_both_of_its_sources_and_a_source_without_a_value_on_none() {
        let a = "a".repeat(32);
        let b = "b".repeat(32);
        let filled = with_same_as(vec![
            (
                "https://home.example".into(),
                vec![shown("max", Some(&a)), shown("api", None)],
            ),
            (
                "https://lab.example".into(),
                vec![
                    shown("max", Some(&a)),
                    shown("pro", Some(&b)),
                    shown("other", None),
                ],
            ),
        ]);
        let home = &filled[0].1;
        let lab = &filled[1].1;
        assert_eq!(home[0].same_as, [same("https://lab.example", "max")]);
        assert_eq!(lab[0].same_as, [same("https://home.example", "max")]);
        assert!(
            home[1].same_as.is_empty() && lab[1].same_as.is_empty() && lab[2].same_as.is_empty()
        );
    }

    #[test]
    fn two_sources_of_one_node_can_be_the_same() {
        let a = "a".repeat(32);
        let filled = with_same_as(vec![(
            "https://lab.example".into(),
            vec![shown("one", Some(&a)), shown("two", Some(&a))],
        )]);
        assert_eq!(filled[0].1[0].same_as, [same("https://lab.example", "two")]);
        assert_eq!(filled[0].1[1].same_as, [same("https://lab.example", "one")]);
    }
}
