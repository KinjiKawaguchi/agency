//! What the page says under the code of a request that waits, of how it gets approved: why the codes are compared, where
//! each org's request is approved (one of the account's devices there, or only the node's machine), and the command that
//! approves on the node's machine. The words are `desktop-words`', the facts are the node's list (`Approval`), and a list
//! that could not be read says no org and still gives the command: the web's own fallback, which the node gives its owner
//! in full.
use desktop_pairing::Approval;
use desktop_words::Words;

/// The explanation, ready to draw.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct ApprovalText {
    pub why: &'static str,
    /// The org and what to do there, in the node's order.
    pub orgs: Vec<(String, String)>,
    pub command: String,
    pub note: &'static str,
}

pub(super) fn approval_text(words: Words, approval: Option<&Approval>) -> ApprovalText {
    let orgs = approval
        .map(|approval| {
            approval
                .orgs
                .iter()
                .map(|org| {
                    let sentence = if org.devices.is_empty() {
                        words.pairing_approval_node_only().to_owned()
                    } else {
                        words.pairing_approval_from(&words.pairing_approval_devices(&org.devices))
                    };
                    (org.org.to_string(), sentence)
                })
                .collect()
        })
        .unwrap_or_default();
    let command = approval
        .and_then(|approval| approval.command.clone())
        .unwrap_or_else(|| words.pairing_approval_command().to_owned());
    ApprovalText {
        why: words.pairing_approval_why(),
        orgs,
        command,
        note: words.pairing_approval_note(),
    }
}

#[cfg(test)]
mod tests {
    use super::{ApprovalText, approval_text};
    use agency_proto::Id;
    use desktop_pairing::{Approval, ApprovalOrg};
    use desktop_words::Words;

    fn org(name: &str, devices: &[&str]) -> ApprovalOrg {
        ApprovalOrg {
            org: Id::parse(name).unwrap(),
            devices: devices.iter().map(|label| (*label).to_owned()).collect(),
        }
    }

    #[test]
    fn an_org_with_devices_says_where_one_approves_and_one_without_says_the_nodes_machine() {
        let approval = Approval {
            orgs: vec![org("acme", &["iPhone", "Mac"]), org("lab", &[])],
            command: Some("/opt/agency --dir /d device-add".to_owned()),
        };
        let text = approval_text(Words::Japanese, Some(&approval));
        assert_eq!(text.orgs.len(), 2);
        assert_eq!(text.orgs[0].0, "acme");
        assert!(text.orgs[0].1.starts_with("「iPhone」「Mac」 のどれかで"));
        assert_eq!(text.orgs[1].0, "lab");
        assert_eq!(text.orgs[1].1, Words::Japanese.pairing_approval_node_only());
        assert_eq!(text.command, "/opt/agency --dir /d device-add");
    }

    #[test]
    fn a_node_that_gave_no_command_gives_the_webs_fallback() {
        let approval = Approval {
            orgs: vec![org("acme", &[])],
            command: None,
        };
        assert_eq!(
            approval_text(Words::English, Some(&approval)).command,
            "agency device-add"
        );
    }

    #[test]
    fn a_list_that_could_not_be_read_names_no_org_and_still_says_how() {
        let text = approval_text(Words::English, None);
        assert_eq!(
            text,
            ApprovalText {
                why: Words::English.pairing_approval_why(),
                orgs: vec![],
                command: "agency device-add".to_owned(),
                note: Words::English.pairing_approval_note(),
            }
        );
    }

    #[test]
    fn the_labels_are_said_as_the_node_listed_them() {
        let approval = Approval {
            orgs: vec![org("acme", &["B", "A"])],
            command: None,
        };
        let text = approval_text(Words::English, Some(&approval));
        assert!(text.orgs[0].1.contains("“B”, “A”"), "{}", text.orgs[0].1);
    }
}
