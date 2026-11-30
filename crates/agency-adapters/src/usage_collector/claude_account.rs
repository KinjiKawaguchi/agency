//! The account a Claude login is signed in to, so that the node can tell one subscription signed in on two nodes
//! (docs/protocol.md, "Funding"). Only `oauthAccount.accountUuid` of the login's `.claude.json` is read: the file holds
//! no token, but it can hold other settings, such as the `env` of an MCP server, so nothing else is kept, and a failure
//! is one fixed text that holds none of the file.
use serde::Deserialize;
use std::fmt;
use std::path::{Path, PathBuf};

/// The file Claude Code keeps a login's account in: `.claude.json` in `CLAUDE_CONFIG_DIR`, or in the home directory
/// for the default login.
pub fn account_file(config_dir: Option<&Path>, home: &Path) -> PathBuf {
    config_dir.unwrap_or(home).join(".claude.json")
}

/// Why the account could not be read. Whatever went wrong (no file, an unreadable one, not JSON, no account, an id
/// that is no UUID), it says the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountUnread;

impl fmt::Display for AccountUnread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the login's account could not be read")
    }
}

/// The one field read of the file.
#[derive(Deserialize)]
struct AccountFile {
    #[serde(rename = "oauthAccount")]
    oauth_account: Option<OauthAccount>,
}

#[derive(Deserialize)]
struct OauthAccount {
    #[serde(rename = "accountUuid")]
    account_uuid: Option<String>,
}

/// The login's account id: a UUID, as Claude Code writes one.
pub fn account_id(path: &Path) -> Result<String, AccountUnread> {
    let text = std::fs::read_to_string(path).map_err(|_| AccountUnread)?;
    let file: AccountFile = serde_json::from_str(&text).map_err(|_| AccountUnread)?;
    let id = file
        .oauth_account
        .and_then(|account| account.account_uuid)
        .ok_or(AccountUnread)?;
    is_uuid(&id).then_some(id).ok_or(AccountUnread)
}

/// Whether `text` is a UUID written in hex with its four dashes (`8-4-4-4-12`).
fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5";

    fn written(text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".claude.json");
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    #[test]
    fn the_file_is_in_the_config_directory_or_in_the_home_directory() {
        let home = Path::new("/home/alice");
        assert_eq!(
            account_file(None, home),
            PathBuf::from("/home/alice/.claude.json")
        );
        assert_eq!(
            account_file(Some(Path::new("/home/alice/.claude-work")), home),
            PathBuf::from("/home/alice/.claude-work/.claude.json")
        );
    }

    #[test]
    fn only_the_account_uuid_is_read() {
        let text = format!(
            r#"{{"oauthAccount":{{"accountUuid":"{UUID}","emailAddress":"alice@example.com","organizationUuid":"00000000-0000-4000-8000-000000000000"}},"mcpServers":{{"x":{{"env":{{"TOKEN":"MARKER-secret"}}}}}}}}"#
        );
        let (_dir, path) = written(&text);
        assert_eq!(account_id(&path), Ok(UUID.to_owned()));
    }

    #[test]
    fn every_failure_says_the_same_and_holds_none_of_the_file() {
        let marker = "MARKER-secret-0xdeadbeef";
        let cases = [
            format!(r#"{{"mcpServers":{{"x":{{"env":{{"TOKEN":"{marker}"}}}}}}}}"#),
            format!(r#"{{"oauthAccount":{{"accountUuid":"{marker}"}}}}"#),
            format!(r#"{{"oauthAccount":{{"accountUuid":7}},"env":"{marker}"}}"#),
            format!(r#"{{"oauthAccount":"{marker}""#),
            format!("{marker} not json"),
        ];
        for text in cases {
            let (_dir, path) = written(&text);
            let error = account_id(&path).unwrap_err().to_string();
            assert_eq!(error, "the login's account could not be read", "{text}");
            assert!(!error.contains("MARKER") && !error.contains("deadbeef"));
        }
        let missing = Path::new("/nonexistent/.claude.json");
        assert_eq!(account_id(missing), Err(AccountUnread));
    }

    #[test]
    fn an_id_is_a_uuid_with_its_dashes() {
        assert!(is_uuid(UUID));
        for bad in [
            "",
            "6f1c2d3e4a5b4c6d8e7f90a1b2c3d4e5",
            "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e",
            "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4eg",
            "6f1c2d3e_4a5b-4c6d-8e7f-90a1b2c3d4e5",
        ] {
            assert!(!is_uuid(bad), "{bad}");
        }
    }
}
