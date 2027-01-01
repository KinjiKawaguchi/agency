//! Where a push message may be sent. The host is checked against a list when the subscription is made and
//! again when a message is sent; this checks the addresses the name resolves to when connecting, so that a
//! name that later points inside the machine's network (DNS rebinding) is refused too.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::public_address::{public_addresses, Lookup};

/// Resolves a name with `lookup` and refuses it when any address it got is not public (`public_address`, the rule
/// of `checked_url` too), or when it got none.
pub struct PublicOnly {
    lookup: Lookup,
}

impl PublicOnly {
    pub fn new(lookup: Lookup) -> Self {
        Self { lookup }
    }
}

/// Why there is no address to connect to: nothing was asked of the machine behind the name.
#[derive(Debug)]
pub struct NoAddress(pub &'static str);

impl std::fmt::Display for NoAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for NoAddress {}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let lookup = self.lookup.clone();
        Box::pin(async move {
            let public = public_addresses(&lookup, name.as_str().to_owned(), 0)
                .await
                .map_err(|_| NoAddress("the name does not resolve to public addresses only"))?;
            let addresses: Addrs = Box::new(public.into_iter());
            Ok(addresses)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::public_address::system_lookup;
    use std::net::SocketAddr;
    use std::sync::Arc;

    /// A resolver that gives `answer` in one answer.
    fn answering(answer: &[&str]) -> PublicOnly {
        let answer: Vec<SocketAddr> = answer
            .iter()
            .map(|address| SocketAddr::new(address.parse().unwrap(), 0))
            .collect();
        PublicOnly::new(Arc::new(move |_host, _port| {
            let answer = answer.clone();
            Box::pin(async move { Ok(answer) })
        }))
    }

    async fn resolved(resolver: &PublicOnly) -> Result<Vec<SocketAddr>, String> {
        resolver
            .resolve("push.example".parse().unwrap())
            .await
            .map(Iterator::collect)
            .map_err(|error| error.to_string())
    }

    #[tokio::test]
    async fn a_name_that_resolves_only_inside_the_machine_is_refused() {
        let outcome = PublicOnly::new(system_lookup())
            .resolve("localhost".parse().unwrap())
            .await;
        assert!(outcome.is_err());
    }

    #[tokio::test]
    async fn a_name_is_refused_when_any_address_of_one_answer_is_not_public_first_or_last() {
        for answer in [
            ["8.8.8.8", "127.0.0.1"],
            ["127.0.0.1", "8.8.8.8"],
            ["2a00:1450::1", "::1"],
            ["8.8.8.8", "2001::1"],
        ] {
            assert!(resolved(&answering(&answer)).await.is_err(), "{answer:?}");
        }
        assert!(resolved(&answering(&[])).await.is_err(), "no address");
        assert_eq!(
            resolved(&answering(&["8.8.8.8", "2a00:1450::1"]))
                .await
                .unwrap(),
            [
                "8.8.8.8:0".parse::<SocketAddr>().unwrap(),
                "[2a00:1450::1]:0".parse().unwrap()
            ],
            "an answer of public addresses only is kept whole"
        );
    }
}
