//! `federation` in `config.json`: how this node takes the signed reads other nodes make of it.
use agency_proto::client::node_id;
use agency_proto::Id;
use serde::{Deserialize, Serialize};

/// The most accounts that may be listed in `unboundReadAccounts`, and in `fundingReaders`.
pub const MOST_UNBOUND_ACCOUNTS: usize = 100;

/// The section can be left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct FederationConfig {
    /// Take no signed read that names no node (see "Signed reads" in docs/protocol.md), except the read of the
    /// node's `about`. Turn it on once every node of the org lists `readAudience`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub require_read_audience: bool,
    /// Accounts whose reads that name no node this node still takes, although it has taken a bound read from
    /// them or requires them. For an account that reads from two nodes, one of which is not updated yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unbound_read_accounts: Vec<Id>,
    /// Who may read this node's funding (`GET /fed/v1/orgs/{org}/funding`): each source's usage, never how the node
    /// reaches it. Empty by default, so the node answers no one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub funding_readers: Vec<FundingReader>,
    /// Take, write and connect to a team's node at an address that is not on the public internet (loopback, private,
    /// link-local, unspecified). Off by default: for tests and a network of nodes on one LAN. A version signed by an
    /// agent's unit key never places a team there, whatever this says.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub allow_local_origins: bool,
}

/// One reader of this node's funding: a member of an org, with the fingerprint of the account key the org's definition
/// gave them when `agency funding allow` wrote the entry. A read is answered only when it is that member's in that org,
/// signed by that key: an account of the same id in another org, or the member after a change of key, is not this
/// reader.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FundingReader {
    pub org: Id,
    pub member: Id,
    /// The fingerprint of the member's account key (`PublicKey::fingerprint`, 32 lowercase hex digits).
    pub key: String,
}

impl FundingReader {
    pub fn new(org: Id, member: Id, key: String) -> Self {
        Self { org, member, key }
    }

    /// Whether a read in `org` by `member`, signed by the key whose fingerprint is `key`, is this reader's.
    pub fn is(&self, org: &Id, member: &Id, key: &str) -> bool {
        &self.org == org && &self.member == member && self.key == key
    }
}

/// Whether `text` is written as a key's fingerprint: 32 lowercase hex digits.
fn is_fingerprint(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl FederationConfig {
    /// These settings with `allowLocalOrigins` on.
    pub fn with_local_origins(self) -> Self {
        Self {
            allow_local_origins: true,
            ..self
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Why these settings cannot be used with a node at `url`, in words for the owner.
    pub fn check(&self, url: &str) -> Result<(), String> {
        if self.unbound_read_accounts.len() > MOST_UNBOUND_ACCOUNTS {
            return Err(format!(
                "federation.unboundReadAccounts has more than {MOST_UNBOUND_ACCOUNTS} entries"
            ));
        }
        if self.funding_readers.len() > MOST_UNBOUND_ACCOUNTS {
            return Err(format!(
                "federation.fundingReaders has more than {MOST_UNBOUND_ACCOUNTS} entries"
            ));
        }
        if let Some(bad) = self
            .funding_readers
            .iter()
            .find(|reader| !is_fingerprint(&reader.key))
        {
            return Err(format!(
                "federation.fundingReaders: the key of {} in {} is not a key's fingerprint (32 lowercase hex digits); run agency funding allow again",
                bad.member, bad.org
            ));
        }
        if self.require_read_audience && node_id(url).is_none() {
            return Err(format!(
                "federation.requireReadAudience needs `url` to be this node's origin written as https://<host>[:<port>] (or http:// on a loopback address); \"{url}\" is not, so other nodes cannot name this node in a read"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_can_be_left_out_and_is_then_written_as_nothing() {
        let config: FederationConfig = serde_json::from_str("{}").unwrap();
        assert!(config.is_default());
        assert_eq!(serde_json::to_string(&config).unwrap(), "{}");
    }

    #[test]
    fn an_account_that_is_no_id_is_refused_when_the_section_is_read() {
        let good: FederationConfig =
            serde_json::from_str(r#"{"unboundReadAccounts":["alice","bob-2"]}"#).unwrap();
        assert_eq!(good.unbound_read_accounts.len(), 2);
        for bad in [r#"["Alice"]"#, r#"["a b"]"#, r#"[""]"#, r#"[1]"#] {
            let text = format!(r#"{{"unboundReadAccounts":{bad}}}"#);
            assert!(
                serde_json::from_str::<FederationConfig>(&text).is_err(),
                "{bad}"
            );
        }
        assert!(serde_json::from_str::<FederationConfig>(r#"{"unknown":1}"#).is_err());
        let readers: FederationConfig = serde_json::from_str(
            r#"{"fundingReaders":[{"org":"acme","member":"alice","key":"0123456789abcdef0123456789abcdef"}]}"#,
        )
        .unwrap();
        assert_eq!(readers.funding_readers.len(), 1);
        for bad in [
            r#"["alice"]"#,
            r#"[{"org":"acme","member":"Alice","key":"0123456789abcdef0123456789abcdef"}]"#,
            r#"[{"org":"acme","member":"alice"}]"#,
            r#"[{"org":"acme","member":"alice","key":"k","extra":1}]"#,
        ] {
            let text = format!(r#"{{"fundingReaders":{bad}}}"#);
            assert!(
                serde_json::from_str::<FederationConfig>(&text).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_reader_is_the_member_of_that_org_with_that_key_and_nothing_else() {
        let (acme, other) = (Id::parse("acme").unwrap(), Id::parse("other").unwrap());
        let (alice, bob) = (Id::parse("alice").unwrap(), Id::parse("bob").unwrap());
        let key = "0123456789abcdef0123456789abcdef";
        let reader = FundingReader::new(acme.clone(), alice.clone(), key.to_owned());
        assert!(reader.is(&acme, &alice, key));
        assert!(!reader.is(&other, &alice, key), "another org");
        assert!(!reader.is(&acme, &bob, key), "another member");
        assert!(
            !reader.is(&acme, &alice, "fedcba9876543210fedcba9876543210"),
            "another key"
        );
    }

    #[test]
    fn what_cannot_be_used_is_said_in_words_for_the_owner() {
        let many = FederationConfig {
            unbound_read_accounts: (0..=MOST_UNBOUND_ACCOUNTS)
                .map(|n| Id::parse(&format!("a{n}")).unwrap())
                .collect(),
            ..FederationConfig::default()
        };
        assert!(many
            .check("https://work.example.com")
            .unwrap_err()
            .contains("100"));
        let reader = |member: &str, key: &str| {
            FundingReader::new(
                Id::parse("acme").unwrap(),
                Id::parse(member).unwrap(),
                key.to_owned(),
            )
        };
        let key = "0123456789abcdef0123456789abcdef";
        let readers = FederationConfig {
            funding_readers: (0..=MOST_UNBOUND_ACCOUNTS)
                .map(|n| reader(&format!("a{n}"), key))
                .collect(),
            ..FederationConfig::default()
        };
        let error = readers.check("https://work.example.com").unwrap_err();
        assert!(error.contains("federation.fundingReaders"), "{error}");
        let not_a_key = FederationConfig {
            funding_readers: vec![reader("alice", "0123456789ABCDEF0123456789abcdef")],
            ..FederationConfig::default()
        };
        let error = not_a_key.check("https://work.example.com").unwrap_err();
        assert!(error.contains("alice in acme"), "{error}");
        let one = FederationConfig {
            funding_readers: vec![reader("alice", key)],
            ..FederationConfig::default()
        };
        assert_eq!(one.check("https://work.example.com"), Ok(()));
        let required = FederationConfig {
            require_read_audience: true,
            ..FederationConfig::default()
        };
        assert_eq!(required.check("https://work.example.com"), Ok(()));
        let error = required.check("http://work.example.com:4400").unwrap_err();
        assert!(error.contains("federation.requireReadAudience"), "{error}");
        assert_eq!(
            FederationConfig::default().check("http://lan.example:4400"),
            Ok(())
        );
    }
}
