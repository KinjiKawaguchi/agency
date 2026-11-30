//! `agency org-create` and `root-rotate`: an org made on this node, whose account becomes its root key, and
//! the move of an org to a new root key.
use agency_core::{orgs, Node};
use agency_proto::org::SignedOrg;
use anyhow::Result;
use clap::Args;

/// Creates an org (this node's account becomes its root key)
#[derive(Args)]
pub struct OrgCreate {
    #[arg(long)]
    org: String,
    #[arg(long)]
    label: String,
    /// Keep the org's root key under a passphrase, asked for twice now and at each signing. Without this the key file
    /// is not sealed. Only for a key kept in a file (not the keychain); nothing is kept of the passphrase.
    #[arg(long)]
    passphrase: bool,
}

/// Moves an org to a new root key (on the root key's node): the next version names it, signed by the
/// current root key; the old key is forgotten once it is published
#[derive(Args)]
pub struct RootRotate {
    #[arg(long)]
    org: String,
    /// Keep the new root key under a passphrase, asked for twice now and at each signing (a key kept in a file).
    #[arg(long)]
    passphrase: bool,
    /// Keep the new root key in the clear, as a plain file: the way down from a key kept under a passphrase, which a
    /// rotation otherwise refuses to leave without being told.
    #[arg(long, conflicts_with = "passphrase")]
    no_passphrase: bool,
}

pub fn org_create(node: &Node, args: OrgCreate) -> Result<()> {
    agency_node::passphrase_prompt::choose_for_new_key(node, args.passphrase)
        .map_err(anyhow::Error::msg)?;
    let doc = orgs::create(node, crate::id(&args.org)?, args.label)?;
    println!("{}", created_line(&doc));
    Ok(())
}

/// What `org-create` says: the fingerprint is the root key's, the one in the definition, which the root key's
/// store made and which is not the account's key.
fn created_line(doc: &SignedOrg) -> String {
    format!(
        "Created org {}. Root key fingerprint: {}",
        doc.body.org,
        doc.body.root.public_key.fingerprint()
    )
}

pub fn root_rotate(node: &Node, args: RootRotate) -> Result<()> {
    let org = args.org;
    agency_node::passphrase_prompt::choose_for_rotation(
        node,
        &crate::id(&org)?,
        args.passphrase,
        args.no_passphrase,
    )
    .map_err(anyhow::Error::msg)?;
    let doc = orgs::rotate_root(node, &crate::id(&org)?)?;
    println!(
        "Org {org} has a new root key, fingerprint {} (version {})",
        doc.body.root.public_key.fingerprint(),
        doc.body.version
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::keys::AccountKey;
    use agency_proto::org::{Person, Root};
    use agency_proto::signed::{Kind, Signed};
    use agency_proto::{Id, OrgDefinition};

    #[test]
    fn the_fingerprint_org_create_prints_is_the_root_keys_and_not_the_accounts() {
        let account = AccountKey::from_seed([1; 32]);
        let root_key = AccountKey::from_seed([2; 32]);
        let alice = Id::parse("alice").unwrap();
        let body = OrgDefinition::new(
            Id::parse("acme").unwrap(),
            "Acme".into(),
            Root::new(alice.clone(), root_key.public()),
            "2026-11-24T12:00:00Z".into(),
        )
        .with_people(vec![Person::new(
            alice.clone(),
            "Alice",
            alice.clone(),
            account.public(),
        )]);
        let doc = Signed::sign(Kind::Org, body, alice, &root_key).unwrap();
        let line = created_line(&doc);
        assert!(
            line.ends_with(&doc.body.root.public_key.fingerprint()),
            "{line}"
        );
        assert!(
            !line.contains(&account.public().fingerprint()),
            "the account key's fingerprint is not the root key's: {line}"
        );
    }
}
