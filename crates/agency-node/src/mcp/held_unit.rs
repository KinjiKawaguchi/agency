//! The unit an `agency mcp` server holds the delegated key of (`--unit`, `--unit-key`): each change opens the node of the
//! data directory, as `agency unit-apply --agent` does, and goes through the same function to the root's node.
use super::org_changes::{Applied, UnitHolder};
use super::Agent;
use agency_adapters::files::DataDir;
use agency_core::agent_unit_changes::{apply_as_agent, set_figures_as_agent, UnitFigures};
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
    /// The holder, once the node holds a version of `org` that delegates `unit` to `key`, and to the agent the server acts
    /// for: a key that holds no delegation, or one delegated to another agent than `--as`, is said when the server
    /// starts, not at the agent's first change.
    pub fn new(open: OpenNode, acting: &Agent, unit: Id, key: AccountKey) -> Result<Self, String> {
        let held = Self {
            open,
            org: acting.org.clone(),
            unit,
            key,
        };
        let delegated = held.agent()?;
        let acts_as = held.org_id_of(acting)?;
        if acts_as != delegated {
            return Err(format!(
                "unit {} of org {} is delegated to {delegated}, and this server acts as {} ({acts_as} of the org): start it with the --as of {delegated}",
                held.unit, held.org, acting.name
            ));
        }
        Ok(held)
    }

    /// The org's id of the agent the server acts for: what the team's `people` maps its name to on this node, or the
    /// name itself, as a team's runtime reports an agent of the org.
    fn org_id_of(&self, acting: &Agent) -> Result<Id, String> {
        let mapped = self
            .node()?
            .hosted(&acting.org, &acting.team)
            .and_then(|hosted| hosted.people.get(&acting.name).cloned());
        match mapped {
            Some(id) => Ok(id),
            None => Id::parse(&acting.name).map_err(|_| {
                format!(
                    "{} is no agent of org {}: the team maps it to no id and it is not one",
                    acting.name, acting.org
                )
            }),
        }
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
        .await;
        applied(sent)
    }

    async fn set_figures(
        &self,
        figures: UnitFigures,
        note: Option<String>,
    ) -> Result<Applied, String> {
        let agent = self.agent()?;
        let node = self.node()?;
        let sent = set_figures_as_agent(
            &node, &self.org, &self.unit, &agent, &self.key, note, &figures,
        )
        .await;
        applied(sent)
    }
}

/// What the root's node did, in the tool's terms.
fn applied(sent: agency_core::Result<Sent>) -> Result<Applied, String> {
    Ok(match sent.map_err(|error| error.to_string())? {
        Sent::Marked(doc) => Applied::Marked {
            version: doc.body.version,
        },
        Sent::Held(held) => Applied::Held {
            pending: held.pending,
            message: held.message,
        },
    })
}
