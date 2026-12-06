//! Where a push message may be sent. The host is checked against a list when the subscription is made and
//! again when a message is sent; this checks the addresses the name resolves to when connecting, so that a
//! name that later points inside the machine's network (DNS rebinding) is refused too.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::net::SocketAddr;

use crate::public_address::is_public;

/// Resolves a name with the system resolver and keeps only its public addresses; a name with none fails.
pub struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<SocketAddr> = found.filter(|one| is_public(one.ip())).collect();
            if public.is_empty() {
                return Err("the name does not resolve to a public address".into());
            }
            let addresses: Addrs = Box::new(public.into_iter());
            Ok(addresses)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_name_that_resolves_only_inside_the_machine_is_refused() {
        let outcome = PublicOnly.resolve("localhost".parse().unwrap()).await;
        assert!(outcome.is_err());
    }
}
