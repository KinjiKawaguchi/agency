//! The unit an `agency mcp` server holds the delegated key of (`--unit`, `--unit-key`): each change opens the node of the
//! data directory, as `agency unit-apply --agent` does, and goes through the same function to the root's node.
use super::org_changes::{Applied, UnitHolder};
use agency_adapters::files::DataDir;
use agency_core::agent_unit_changes::apply_as_agent;
use agency_core::reorganize::Reorganization;
use agency_core::unit_changes::Sent;
use agency_core::Node;
use agency_proto::agent_unit_keys::delegation_of;
use agency_proto::{AccountKey, Id};
use async_trait::async_trait;
use std::sync::Arc;

/// How the holder reaches the node it signs on: opened again for each change, as a command is.
pub type OpenNode = Box<dyn Fn() -> Result<Arc<Node>, String> + Send + Sync>;

/// Opens the node of `data`, as `agency unit-apply --agent` does.
pub fn opening(data: DataDir) -> OpenNode {
    Box::new(move || {
        crate::open(data.clone(), crate::Overrides::default())
            .map(|opened| opened.node)
            .map_err(|error| format!("cannot open the node: {error:#}"))
    })
}

/// The delegation of `unit` of `org`, held with `key`, on the node `open` reaches.
pub struct HeldUnit {
    open: OpenNode,
    org: Id,
    unit: Id,
    key: AccountKey,
}

impl HeldUnit {
    /// The holder, once the node holds a version of `org` that delegates `unit` to `key`: a key that holds no
    /// delegation is said when the server starts, not at the agent's first change.
    pub fn new(open: OpenNode, org: Id, unit: Id, key: AccountKey) -> Result<Self, String> {
        let held = Self {
            open,
            org,
            unit,
            key,
        };
        held.agent()?;
        Ok(held)
    }

    fn node(&self) -> Result<Arc<Node>, String> {
        (self.open)()
    }

    /// The agent the unit is delegated to with this key, in the version the node holds now.
    fn agent(&self) -> Result<Id, String> {
        let definition = self
            .node()?
            .store()
            .load_org(&self.org)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("this node holds no version of org {}", self.org))?
            .body;
        match delegation_of(&definition, &self.unit) {
            Some(one) if one.public_key == self.key.public() => Ok(one.agent.clone()),
            Some(_) => Err(format!(
                "unit {} of org {} is delegated with another key than this one",
                self.unit, self.org
            )),
            None => Err(format!(
                "unit {} of org {} is delegated to no agent",
                self.unit, self.org
            )),
        }
    }
}

#[async_trait]
impl UnitHolder for HeldUnit {
    fn unit(&self) -> String {
        self.unit.to_string()
    }

    fn described(&self, change: &Reorganization) -> Vec<String> {
        let current = self
            .node()
            .ok()
            .and_then(|node| node.store().load_org(&self.org).ok().flatten());
        agency_core::change_plan::describe(change, current.as_ref().map(|doc| &doc.body))
    }

    async fn apply(&self, change: Reorganization, note: Option<String>) -> Result<Applied, String> {
        let agent = self.agent()?;
        let node = self.node()?;
        let sent = apply_as_agent(
            &node, &self.org, &self.unit, &agent, &self.key, note, &change,
        )
        .await
        .map_err(|error| error.to_string())?;
        Ok(match sent {
            Sent::Marked(doc) => Applied::Marked {
                version: doc.body.version,
            },
            Sent::Held(held) => Applied::Held {
                pending: held.pending,
                message: held.message,
            },
        })
    }
}
