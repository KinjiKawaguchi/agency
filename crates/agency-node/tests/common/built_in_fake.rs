//! A plugin built into the node for the node's tests: one key, a describe, and a read that answers one text part.
use agency_core::ports::{BuiltInKey, BuiltInPlugin, PluginFailure};
use agency_proto::plugin::{Description, ReadRequest};
use agency_proto::Id;
use async_trait::async_trait;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub struct Fake;

#[async_trait]
impl BuiltInPlugin for Fake {
    fn id(&self) -> Id {
        id("agency-fake")
    }
    fn label(&self) -> &str {
        "The node's fake"
    }
    fn reads(&self) -> &str {
        "Nothing, in the node's own words"
    }
    fn key_count(&self) -> usize {
        1
    }
    fn describe(&self) -> Description {
        serde_json::from_value(serde_json::json!({
            "plugins": ["agency-plugin/1"], "version": "7.0.0", "settings": [], "rules": []
        }))
        .unwrap()
    }
    async fn read(&self, _: &ReadRequest, _: &[BuiltInKey]) -> Result<Vec<u8>, PluginFailure> {
        Ok("{\"parts\":[{\"type\":\"text\",\"text\":\"hello\"}],\"translations\":{\"ja\":[{\"type\":\"text\",\"text\":\"こんにちは\"}]},\"measures\":[]}".as_bytes().to_vec())
    }
}
