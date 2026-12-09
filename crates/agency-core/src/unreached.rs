//! Why a team has no numbers on a screen of the whole org (`evaluation`, `effort`, `tickets`): the sentence of this node
//! and, where the reason is about another node, the code of it (docs/protocol.md, "Reason codes"). The code is set from
//! what this node saw (a status, a failed read, a check of the answer), never from the words of the other node, and a
//! reason that is not about another node (a team's own runtime, a team with no repository) has none.
use agency_proto::evaluation::TeamUnavailable;
use agency_proto::reason::ReasonCode;
use agency_proto::Id;

/// A reason a team has none, as its sentence and its code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreached {
    pub reason: String,
    pub code: Option<ReasonCode>,
}

impl Unreached {
    /// A reason that is not about another node: its sentence and no code.
    pub fn said(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            code: None,
        }
    }

    /// A reason about another node: its sentence and its code.
    pub fn coded(reason: impl Into<String>, code: ReasonCode) -> Self {
        Self {
            reason: reason.into(),
            code: Some(code),
        }
    }

    /// The entry of `team` in the answer's list of the teams that have none.
    pub fn of_team(self, team: Id) -> TeamUnavailable {
        TeamUnavailable::new(team, self.reason).with_code(self.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_with_no_code_is_listed_with_none() {
        let team = Id::parse("app").unwrap();
        let listed = Unreached::said("no repositories").of_team(team.clone());
        assert_eq!(listed.team, team);
        assert_eq!(listed.reason, "no repositories");
        assert_eq!(listed.code, None);
    }

    #[test]
    fn a_reason_about_another_node_is_listed_with_its_code() {
        let listed = Unreached::coded("it did not answer", ReasonCode::CouldNotReach)
            .of_team(Id::parse("app").unwrap());
        assert_eq!(listed.code, Some(ReasonCode::CouldNotReach));
    }
}
