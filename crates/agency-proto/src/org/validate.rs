//! What makes an org definition well formed, for every version old and new.
use super::{is_node_origin, label_ok, unique, unique_keys, Device, OrgDefinition, TeamPlan};
use crate::ids::Id;
use crate::keys::PublicKey;
use std::collections::HashSet;

impl OrgDefinition {
    /// A recovery key that is also the root key or an account key would be kept on a node, which defeats it; a
    /// new root key a started recovery names is no account key either.
    fn are_recovery_keys_apart(&self) -> bool {
        let root = &self.root;
        let pending = root.pending.as_ref();
        let new_root = pending.and_then(|one| one.public_key.as_ref());
        let accounts: HashSet<&PublicKey> = self
            .people
            .iter()
            .filter_map(|p| p.public_key.as_ref())
            .collect();
        let held: HashSet<&PublicKey> = accounts
            .iter()
            .copied()
            .chain([Some(&root.public_key), new_root].into_iter().flatten())
            .collect();
        let recovery_keys = [
            root.recovery.as_ref(),
            pending.and_then(|one| one.recovery.as_ref()),
        ];
        let is_recovery_apart = recovery_keys
            .into_iter()
            .flatten()
            .all(|key| !held.contains(key));
        is_recovery_apart && new_root.is_none_or(|key| !accounts.contains(key))
    }

    /// The node a started recovery names is an origin and goes with the new root key it is the home of.
    fn is_pending_node_well_formed(&self) -> bool {
        self.root.pending.as_ref().is_none_or(|pending| {
            pending
                .node
                .as_deref()
                .is_none_or(|node| pending.public_key.is_some() && is_node_origin(node))
        })
    }

    /// Device labels are well formed; device keys are not account or root keys, are not revoked, and are unique in
    /// the org; device ids are unique per person. Each refusal names its cause, so that whoever approves a device
    /// knows what to change: a revoked key, for one, means the device needs a new key.
    fn validate_devices(&self) -> Result<(), String> {
        let node_keys = self.node_keys();
        let devices: Vec<&Device> = self.people.iter().flat_map(|p| &p.devices).collect();
        if !devices.iter().all(|device| label_ok(&device.label)) {
            return Err("a device's label is empty, longer than 80 characters, or holds a control character".into());
        }
        if devices
            .iter()
            .any(|device| node_keys.contains(&device.public_key))
        {
            return Err("a device's key is an account key or the root key".into());
        }
        if devices
            .iter()
            .any(|device| self.revoked.contains(&device.public_key))
        {
            return Err(
                "a device's key was removed from the org and is revoked: the device needs a new key".into(),
            );
        }
        if !unique_keys(devices.iter().map(|d| &d.public_key)) {
            return Err("two devices have the same key".into());
        }
        if !self
            .people
            .iter()
            .all(|p| unique(p.devices.iter().map(|d| &d.id)))
        {
            return Err("a person has two devices with the same id".into());
        }
        Ok(())
    }

    /// Checks the definition: label lengths, duplicate ids, keys, and that its units, heads, people and teams refer
    /// to each other correctly, in whichever shape it is written.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_any_shape()
    }

    /// `validate`, for either shape.
    pub(crate) fn validate_any_shape(&self) -> Result<(), String> {
        if !label_ok(&self.label) || self.version == 0 || (self.version == 1) != self.prev.is_none()
        {
            return Err("malformed org label or version".into());
        }
        if !unique(self.people.iter().map(|p| &p.id))
            || !unique(self.people.iter().map(|p| &p.account))
        {
            return Err("a person or an account appears twice".into());
        }
        let are_node_keys_ed25519 = self.node_keys().into_iter().all(PublicKey::is_ed25519);
        if !self.are_recovery_keys_apart() {
            return Err(
                "a recovery key, or a key a started recovery names, is the root key or an account key"
                    .into(),
            );
        }
        if !self.is_pending_node_well_formed() {
            return Err(
                "the node a started recovery names is not an origin, or there is no new root key to go with it"
                    .into(),
            );
        }
        if !are_node_keys_ed25519 {
            return Err("account and root keys must be Ed25519".into());
        }
        self.validate_hosted()?;
        if !self.people.iter().all(|p| label_ok(&p.label)) {
            return Err("malformed person label".into());
        }
        match self.shape {
            None => self.validate_departments_and_teams()?,
            Some(crate::org_units::UNIT_SHAPE) => {
                crate::org_units::validate(self)?;
                crate::target::validate(self)?;
            }
            Some(other) => return Err(format!("unknown shape {other}")),
        }
        let plans: Vec<TeamPlan> = self.teams().filter_map(|t| t.plan).collect();
        if !plans.iter().all(|plan| plan.allocation.total() == 100) {
            return Err("a team's plan allocation does not add up to 100".into());
        }
        crate::outcome::validate(self)?;
        crate::seat::validate(self)?;
        crate::unit_keys::validate(self)?;
        crate::agent_unit_keys::validate(self)?;
        self.validate_devices()
    }

    /// The structure of a definition written with departments and teams, which holds none of the fields of one
    /// written in units: the two shapes never mix.
    fn validate_departments_and_teams(&self) -> Result<(), String> {
        let has_unit_fields = self.head.is_some()
            || !self.units.is_empty()
            || !self.agents.is_empty()
            || !self.nodes.is_empty()
            || self
                .people
                .iter()
                .any(|p| p.unit.is_some() || p.kind.is_some())
            || self.seats.iter().any(|seat| seat.unit.is_some());
        if has_unit_fields {
            return Err(
                "a definition with no shape has a field of one written in units (units, agents, nodes, head, unit, kind)"
                    .into(),
            );
        }
        if !unique(self.departments.iter().map(|d| &d.id))
            || !unique(self.teams.iter().map(|t| &t.id))
        {
            return Err("a department or a team appears twice".into());
        }
        let departments: HashSet<_> = self.departments.iter().map(|d| &d.id).collect();
        let people: HashSet<_> = self.people.iter().map(|p| &p.id).collect();
        let is_known_department =
            |id: &Option<Id>| id.as_ref().is_none_or(|one| departments.contains(one));
        if !self.departments.iter().all(|d| {
            label_ok(&d.label)
                && is_known_department(&d.parent)
                && d.head.as_ref().is_none_or(|h| people.contains(h))
        }) {
            return Err("malformed department label, or its parent or head is missing".into());
        }
        if self.has_department_cycle() {
            return Err("a department is under itself".into());
        }
        if !self
            .people
            .iter()
            .all(|p| is_known_department(&p.department))
        {
            return Err("a person's department is missing".into());
        }
        if !self.teams.iter().all(|t| {
            label_ok(&t.label) && is_known_department(&t.department) && is_node_origin(&t.node)
        }) {
            return Err("malformed team label, department, or node URL".into());
        }
        Ok(())
    }

    /// A member has an account key exactly when it is not hosted. A hosted member's account is its member id,
    /// it has at least one device (its only way to act), and it is never the root's account, whose node holds
    /// the root key.
    fn validate_hosted(&self) -> Result<(), String> {
        for person in &self.people {
            if person.public_key.is_some() == person.is_hosted() {
                return Err(format!(
                    "member {} must have an account key, or be hosted with none",
                    person.id
                ));
            }
            let is_hosted_well = person.account == person.id
                && !person.devices.is_empty()
                && person.account != self.root.account;
            if person.is_hosted() && !is_hosted_well {
                return Err(format!(
                    "hosted member {} needs its member id as its account, a device, and not to be the root",
                    person.id
                ));
            }
        }
        Ok(())
    }

    /// Whether following parents from some department leads back to it. Departments form a tree.
    fn has_department_cycle(&self) -> bool {
        let parent_of = |id: &Id| {
            self.departments
                .iter()
                .find(|one| &one.id == id)
                .and_then(|one| one.parent.as_ref())
        };
        self.departments.iter().any(|start| {
            let mut at = start.parent.as_ref();
            for _ in 0..self.departments.len() {
                match at {
                    Some(id) if id == &start.id => return true,
                    Some(id) => at = parent_of(id),
                    None => return false,
                }
            }
            at.is_some()
        })
    }
}
