//! `agency org-forget`: on the root's node, forgets an org that is no longer used. What keeps it in use is listed and
//! nothing is moved; otherwise the command says what moves where and what cannot be undone, asks at the terminal, and
//! the root key's own check (a keychain's presence, a passphrase) confirms.
use agency_core::orgs::{self, Forgotten};
use agency_core::Node;
use anyhow::{bail, Result};
use clap::Args;

/// Forgets an org that is no longer used (on the root key's node): no team on any node and no member but the root's
/// person. Its definition, history and keys move into a dated archive, and the apps stop listing it
#[derive(Args)]
pub struct OrgForget {
    #[arg(long)]
    org: String,
}

pub fn org_forget(node: &Node, args: OrgForget) -> Result<()> {
    let org = crate::id(&args.org)?;
    let current = node
        .store()
        .load_org(&org)?
        .ok_or_else(|| anyhow::anyhow!("this node has no org {org}"))?;
    if !orgs::is_root(node, &current) {
        bail!("this node does not hold the root key of org {org}");
    }
    let uses = orgs::still_used(node, &current)?;
    if !uses.is_empty() {
        bail!("{}", refusal(&org, &uses));
    }
    println!("{}", warning(&org));
    if !crate::prompt::confirm(&format!("Forget org {org}?")) {
        bail!("org {org} was not forgotten");
    }
    let forgotten = orgs::forget(node, &org)?;
    println!("{}", done_lines(&org, &forgotten).join("\n"));
    Ok(())
}

/// Why the org is not forgotten, one line for each thing that keeps it in use.
fn refusal(org: &agency_proto::Id, uses: &[String]) -> String {
    let lines: Vec<String> = uses.iter().map(|one| format!("  - {one}")).collect();
    format!(
        "org {org} is still used, so it was not forgotten:\n{}",
        lines.join("\n")
    )
}

/// What forgetting does, said before it is asked.
fn warning(org: &agency_proto::Id) -> String {
    format!(
        "Forgetting org {org} moves its definition and history into archive/ in the data directory, and its root key \
         and sequencer key into their stores' archives. This node then no longer has the org: the apps stop listing \
         it, nothing more can be signed for it, and the archive cannot be put back by a command. The id {org} can be \
         used for a new org."
    )
}

fn done_lines(org: &agency_proto::Id, forgotten: &Forgotten) -> Vec<String> {
    let mut lines = vec![format!(
        "Forgot org {org}. Its files are in {}",
        forgotten.archive
    )];
    for key in &forgotten.keys {
        lines.push(match &key.outcome {
            Ok(kept) => format!("Its {} ({}) is in {kept}", key.what, key.fingerprint),
            Err(why) => format!(
                "Its {} ({}) stays where it was: {why}; delete it there yourself",
                key.what, key.fingerprint
            ),
        });
    }
    lines.push("Delete the archive when you no longer want it.".into());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_core::orgs::KeyArchived;
    use agency_proto::Id;

    #[test]
    fn the_refusal_names_every_use_on_its_own_line() {
        let text = refusal(
            &Id::parse("acme").unwrap(),
            &[
                "team app on http://b.example:7700".into(),
                "member bob (Bob)".into(),
            ],
        );
        assert_eq!(
            text,
            "org acme is still used, so it was not forgotten:\n  - team app on http://b.example:7700\n  - member bob (Bob)"
        );
    }

    #[test]
    fn a_key_that_stayed_is_named_with_why() {
        let forgotten = Forgotten {
            archive: "/d/archive/x".into(),
            keys: vec![
                KeyArchived {
                    what: "root key",
                    fingerprint: "aa".into(),
                    outcome: Ok("/k/x/aa.key".into()),
                },
                KeyArchived {
                    what: "sequencer key",
                    fingerprint: "bb".into(),
                    outcome: Err("locked".into()),
                },
            ],
        };
        let lines = done_lines(&Id::parse("acme").unwrap(), &forgotten);
        assert_eq!(lines[1], "Its root key (aa) is in /k/x/aa.key");
        assert!(
            lines[2].contains("sequencer key (bb) stays where it was: locked"),
            "{lines:?}"
        );
    }
}
