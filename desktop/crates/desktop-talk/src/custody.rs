use desktop_client::talk::{Agent, Custody};

/// What the composer says, before anything is typed, of whether the team's node takes a message from this device.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CustodyNote {
    /// The team takes no message: its setting is wrong and its agents are off.
    Off,
    /// The team takes only these custodies, and this device's key is not in one of them.
    Takes { takes: Vec<Custody>, own: Custody },
}

/// `agent` is the list's entry of the agent the person writes to, and nothing while the list has not been read or does
/// not have it: then there is nothing to say. `own` is where this device's key is kept. A node that names the custodies
/// it takes is believed.
pub fn custody_note(agent: Option<&Agent>, own: Custody) -> Option<CustodyNote> {
    let agent = agent?;
    if agent.takes_custody.is_empty() {
        return Some(CustodyNote::Off);
    }
    if agent.takes_custody.contains(&own) {
        return None;
    }
    Some(CustodyNote::Takes {
        takes: agent.takes_custody.clone(),
        own,
    })
}
