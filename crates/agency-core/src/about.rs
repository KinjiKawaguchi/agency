//! What this node says about itself: its release, the contracts it speaks, and its capabilities
//! (docs/compatibility.md, "Discovery"). The Client API serves it to apps; the federation route serves it to
//! the members of an org, so a stranger cannot learn a node's version.
use crate::config::NodeConfig;
use crate::error::Result;
use crate::node::Node;
use crate::oidc_config::is_sign_out_place;
use crate::read_auth::{verify_read_once, ReadAuth};
use agency_proto::about::{About, Capability};
use agency_proto::client::node_id;
use agency_proto::Id;

/// This release of the node. Every crate of the workspace has the version of the release.
pub const NODE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What this node says: no floor for apps, which only the Client API's answer may carry.
pub fn this_node() -> About {
    About::of_release(NODE_VERSION)
}

/// Where Cloudflare Access ends the sign-in of a host it protects: the same path on every host.
pub const ACCESS_SIGN_OUT: &str = "/cdn-cgi/access/logout";

/// Where a person signs out of this node's host name, by the sign-in from outside it is set up with: Access's path, the
/// gateway's sign-out the `oidc` setting names (`signOutUrl`), and none otherwise. The provider's own sign-out is never
/// said in its place: it would end the provider's session and leave the gateway's, with the person still signed in.
pub fn sign_out(config: &NodeConfig) -> Option<String> {
    let access = config.access.as_ref().map(|_| ACCESS_SIGN_OUT.to_owned());
    // `config.json` may be edited by hand while the node runs (`update_config` reads it without the start's check), so
    // a value of another form gives no sign-out, never a link.
    let gateway = || {
        config
            .oidc
            .as_ref()?
            .sign_out_url
            .clone()
            .filter(|place| is_sign_out_place(place))
    };
    access.or_else(gateway)
}

/// What this node tells the app of a guest or a claimant: `this_node`, the oldest app release it serves on each
/// platform when the owner set a floor (`oldestApp`), and where a person signs out (`signOut`). An app compares the
/// floor with itself at start; a peer never reads either.
pub fn for_guests(node: &Node) -> About {
    let config = node.config();
    About {
        oldest_app: config.oldest_app.for_discovery(),
        sign_out: sign_out(&config),
        ..this_node()
    }
}

/// What this node tells the owner's apps: `for_guests`, and the commit it was built from when the build knew it.
/// Only the Client API says it; the federation answer (`of_node`) does not, so a peer never learns the exact commit.
pub fn for_apps(node: &Node) -> About {
    About {
        build: node.build().cloned(),
        ..for_guests(node)
    }
}

/// What the node at `url` says: `this_node`, without `readAudience` when `url` is no node origin, because other
/// nodes name a node by the id of its origin and could then not make a read that this node takes.
pub fn of_node(url: &str) -> About {
    let mut about = this_node();
    if node_id(url).is_none() {
        about
            .capabilities
            .retain(|name| name != Capability::ReadAudience.name());
    }
    about
}

/// The answer to a member's signed read of `path` (`routes::about`): what the node is, and when it first ran its
/// latest releases; it does not depend on who asks once they are a member.
pub fn read_about(node: &Node, org: &Id, auth: &ReadAuth, path: &str) -> Result<About> {
    let doc = crate::unseen::stored_definition(node, org);
    let definition = doc.as_ref().map(|doc| &doc.body);
    verify_read_once(node, definition, doc.is_some(), auth, "GET", path)?;
    Ok(About {
        release_runs: crate::releases::told(node),
        ..of_node(&node.url())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AccessConfig, Account};
    use crate::oidc_config::OidcConfig;

    fn config() -> NodeConfig {
        NodeConfig::new(
            "http://127.0.0.1:4400",
            "127.0.0.1:4400",
            Account {
                id: agency_proto::Id::parse("alice").unwrap(),
                label: "Alice".into(),
            },
            "scrum",
        )
    }

    fn oidc() -> OidcConfig {
        OidcConfig::new(
            "agency.example.com",
            "https://login.example.com/realms/acme",
            "agency-node",
            "s-1",
        )
    }

    #[test]
    fn the_sign_out_is_the_one_of_the_sign_in_the_node_is_set_up_with() {
        assert_eq!(sign_out(&config()), None, "no sign-in from outside");
        let access = AccessConfig::new(
            "agency.example.com",
            "acme.cloudflareaccess.com",
            "a".repeat(64),
            "alice@example.com",
        );
        assert_eq!(
            sign_out(&config().with_access(access)),
            Some(ACCESS_SIGN_OUT.to_owned())
        );
        assert_eq!(
            sign_out(&config().with_oidc(oidc())),
            None,
            "the provider's own sign-out would leave the gateway's session"
        );
        for unchecked in ["javascript:alert(1)", "//evil.example.com/sign_out"] {
            assert_eq!(
                sign_out(&config().with_oidc(oidc().with_sign_out_url(unchecked))),
                None,
                "a hand-edited value that the start would refuse: {unchecked}"
            );
        }
        let gateway = "/oauth2/sign_out?rd=https%3A%2F%2Flogin.example.com%2Flogout";
        assert_eq!(
            sign_out(&config().with_oidc(oidc().with_sign_out_url(gateway))),
            Some(gateway.to_owned())
        );
    }
}
