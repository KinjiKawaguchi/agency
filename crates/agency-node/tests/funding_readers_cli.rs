//! `agency funding allow`, `disallow` and `readers`: the owner lists who may read the node's funding, each entry pinned
//! to the account key the org's definition gives the member when it is written. Run through the `agency` binary.
mod common;

use agency_adapters::files::DataDir;
use agency_core::federation_config::FundingReader;
use agency_core::invites::{invite, join};
use agency_core::ports::ConfigStore;
use agency_core::{node_accounts, orgs, Error};
use agency_proto::org::Role;
use agency_proto::org_units::lift;
use common::{alice, id, joined_bob, memory_runtime, node, Running};

fn agency(alice: &Running, args: &[&str]) -> std::process::Output {
    common::agency_in(&alice.data_dir())
        .args(args)
        .output()
        .unwrap()
}

fn said(output: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn listed(alice: &Running) -> Vec<FundingReader> {
    DataDir::new(alice.data_dir())
        .load_config()
        .unwrap()
        .federation
        .funding_readers
}

#[tokio::test]
async fn allow_pins_the_members_key_now_and_disallow_takes_the_entry_out() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let none = agency(&alice, &["funding", "readers"]);
    assert!(none.status.success(), "{}", said(&none));
    assert!(said(&none).contains("No one may read"), "{}", said(&none));

    let allowed = agency(
        &alice,
        &["funding", "allow", "--org", "acme", "--member", "bob"],
    );
    assert!(allowed.status.success(), "{}", said(&allowed));
    let key = bob.node.key().public().fingerprint();
    assert_eq!(
        listed(&alice),
        [FundingReader::new(id("acme"), id("bob"), key.clone())]
    );
    assert!(said(&allowed).contains(&key), "{}", said(&allowed));

    let again = agency(
        &alice,
        &["funding", "allow", "--org", "acme", "--member", "bob"],
    );
    assert!(again.status.success(), "{}", said(&again));
    assert_eq!(listed(&alice).len(), 1, "allowed again: still one entry");

    let readers = agency(&alice, &["funding", "readers"]);
    assert!(
        said(&readers).contains("bob in acme")
            && said(&readers).contains("the key is the member's"),
        "{}",
        said(&readers)
    );

    let removed = agency(
        &alice,
        &["funding", "disallow", "--org", "acme", "--member", "bob"],
    );
    assert!(removed.status.success(), "{}", said(&removed));
    assert!(listed(&alice).is_empty());
}

#[tokio::test]
async fn allow_refuses_a_member_the_org_does_not_have_and_writes_nothing() {
    let (alice, _) = alice().await;
    for (org, member) in [
        ("acme", "mallory"),
        ("nowhere", "bob"),
        ("acme", "Not An Id"),
    ] {
        let refused = agency(
            &alice,
            &["funding", "allow", "--org", org, "--member", member],
        );
        assert!(
            !refused.status.success(),
            "{org}/{member}: {}",
            said(&refused)
        );
    }
    assert!(listed(&alice).is_empty());
}

#[tokio::test]
async fn readers_says_when_a_pinned_key_is_no_longer_the_members() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let stale = FundingReader::new(id("acme"), id("bob"), "0".repeat(32));
    alice
        .node
        .update_config(|config| config.federation.funding_readers.push(stale))
        .unwrap();
    let readers = agency(&alice, &["funding", "readers"]);
    assert!(
        said(&readers).contains("the member's key changed: run allow again"),
        "{}",
        said(&readers)
    );
}

#[tokio::test]
async fn allow_refuses_an_answerer_and_an_account_that_only_hosts_teams() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let carol = node("carol", memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    let answerer = agency(
        &alice,
        &["funding", "allow", "--org", "acme", "--member", "carol"],
    );
    assert!(!answerer.status.success(), "{}", said(&answerer));
    assert!(said(&answerer).contains("answerer"), "{}", said(&answerer));

    orgs::amend(&alice.node, &id("acme"), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
    node_accounts::set_node(&alice.node, &id("acme"), &id("bob"), true).unwrap();
    let node_account = agency(
        &alice,
        &["funding", "allow", "--org", "acme", "--member", "bob"],
    );
    assert!(!node_account.status.success(), "{}", said(&node_account));
    assert!(
        said(&node_account).contains("only hosts teams"),
        "{}",
        said(&node_account)
    );
    assert!(listed(&alice).is_empty());
}
