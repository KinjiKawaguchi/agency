//! A plugin built into the node ("The plugins built into the node" of "Plugins" in docs/protocol.md): code of the
//! node's release, called in its own process. The node (`agency-adapters`' `Plugins`) gives it the bounds a process
//! would have given, reads its answer as it reads a command's, and gives it the values of its keys.
use crate::ports::PluginFailure;
use agency_proto::plugin::{Description, ReadRequest, SettingValue};
use agency_proto::Id;
use async_trait::async_trait;
use std::collections::BTreeMap;

/// The value of a key a plugin was given. It is held in a type that prints nothing and cannot be serialized: `Debug`
/// says only that it is hidden, and there is no `Display`, `Clone` or `Serialize`, so that formatting what a call
/// holds, or a log line or an error built from it, cannot write the value.
pub struct BuiltInKey(String);

impl BuiltInKey {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value, for the one header it is sent in.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for BuiltInKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("BuiltInKey(hidden)")
    }
}

/// A plugin built into the node. It does no blocking work (it waits only on the node's asynchronous calls), so that
/// the 20 seconds a call may take can stop it, and it connects only to the origins its own section of the protocol
/// names.
#[async_trait]
pub trait BuiltInPlugin: Send + Sync {
    /// Its id, which begins `agency-`.
    fn id(&self) -> Id;
    /// Its name and one line on what it reads: the node's own words, which its entry in `config.json` does not have.
    fn label(&self) -> &str;
    fn reads(&self) -> &str;
    /// How many keys its entry has.
    fn key_count(&self) -> usize;
    /// What it takes and offers (`op: "describe"`).
    fn describe(&self) -> Description;
    /// Refuses a setting of its entry that its specs cannot express (a repository that is not written `owner/name`),
    /// when the node starts. The message continues `plugins[n].settings`: `.repos[1] is not owner/name`.
    fn check_settings(&self, _settings: &BTreeMap<String, SettingValue>) -> Result<(), String> {
        Ok(())
    }
    /// One read for a unit (`op: "read"`): the answer as JSON bytes, which the node reads as a command's. `keys` are
    /// the values of the entry's keys in the entry's order.
    async fn read(
        &self,
        request: &ReadRequest,
        keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_a_key_writes_no_value() {
        let key = BuiltInKey::new("tok3n-value-123".into());
        let formatted = [
            format!("{key:?}"),
            format!("{key:#?}"),
            format!("{:?}", [&key]),
        ];
        for text in formatted {
            assert!(!text.contains("tok3n"), "{text}");
            assert!(text.contains("hidden"), "{text}");
        }
        assert_eq!(key.expose(), "tok3n-value-123");
    }
}
