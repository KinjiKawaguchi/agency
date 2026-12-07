//! `agency invite`, `invites`, `invite-revoke` and `join`: a link to an org made on the root key's node, the ones still open, and
//! withdrawing one; and a node that joins by it.
use crate::id;
use agency_core::invites::{self, join, Joined};
use agency_core::Node;
use agency_proto::Role;
use anyhow::{bail, Result};
use clap::Args;

/// Creates an invite link to an org (on the root key's node)
#[derive(Args)]
pub struct Invite {
    #[arg(long)]
    org: String,
    #[arg(long)]
    department: Option<String>,
    /// A seat of the org, so that whoever joins takes it (with its department); a claim link
    #[arg(long, conflicts_with = "department")]
    seat: Option<String>,
    /// member (reads and answers) or answerer (only answers)
    #[arg(long, default_value = "member")]
    role: String,
}

/// Lists the invites that can still be used (on the root key's node)
#[derive(Args)]
pub struct Invites {
    #[arg(long)]
    org: String,
}

/// Withdraws an invite that has not been used, so that a join with it is refused (on the root key's node)
#[derive(Args)]
pub struct InviteRevoke {
    #[arg(long)]
    org: String,
    /// The invite's code, or its id as `agency invites` lists it. A code is base64url and may begin with "-", which
    /// is still the code and not an option.
    #[arg(allow_hyphen_values = true)]
    invite: String,
}

/// Joins an org from an invite link
#[derive(Args)]
pub struct Join {
    link: String,
    /// Joins without asking for confirmation
    #[arg(long)]
    yes: bool,
}

pub fn invite(node: &Node, args: Invite) -> Result<()> {
    let role = match args.role.as_str() {
        "member" => Role::Member,
        "answerer" => Role::Answerer,
        _ => bail!("--role must be member or answerer"),
    };
    let link = match args.seat.as_deref() {
        Some(seat) => invites::invite_for_seat(node, &id(&args.org)?, id(seat)?, role)?,
        None => {
            let department = args.department.as_deref().map(id).transpose()?;
            invites::invite(node, &id(&args.org)?, department, role)?
        }
    };
    println!("{link}");
    Ok(())
}

pub fn list(node: &Node, args: Invites) -> Result<()> {
    let open = invites::open_invites(node, &id(&args.org)?)?;
    if open.is_empty() {
        println!("No open invites.");
    }
    for one in open {
        println!("{}", line_of(&one));
    }
    Ok(())
}

/// One open invite: its id, what it grants, and when it ends.
fn line_of(one: &invites::OpenInvite) -> String {
    let grants = match (&one.seat, &one.department) {
        (Some(seat), _) => format!("seat {seat}"),
        (None, Some(department)) => format!("department {department}"),
        (None, None) => "no department".to_owned(),
    };
    let role = match one.role {
        Role::Answerer => "answerer",
        _ => "member",
    };
    format!("{}  {role}  {grants}  ends {}", one.id, one.expires_at)
}

pub async fn revoke(node: &Node, args: InviteRevoke) -> Result<()> {
    let done = invites::withdraw_invite(node, &id(&args.org)?, &args.invite).await?;
    println!("{}", revoked_words(&done));
    Ok(())
}

/// What the owner is told of a withdrawal: a join that used the invite and waits for the owner's signature stays held,
/// since withdrawing signs nothing, and the owner is told how to drop it.
fn revoked_words(done: &invites::Withdrawn) -> String {
    let mut words = format!(
        "Withdrew the invite {}; a join with it is refused now.",
        done.invite.id
    );
    if let Some(handle) = &done.held_join {
        words.push_str(&format!(
            "\nA join that used it waits for your signature: {handle}.\nWithdrawing signs nothing, and a later agency root-sign drops that join instead of signing it. To drop it now: agency root-sign --refuse {handle}"
        ));
    }
    words
}

pub async fn join_org(node: &Node, args: Join) -> Result<()> {
    let yes = args.yes;
    match join(node, &args.link, |definition| yes || confirm_join(definition)).await? {
        Joined::Member(doc) => println!(
            "Joined org {} ({}) (version {})",
            doc.body.org,
            agency_proto::org::printable(&doc.body.label),
            doc.body.version
        ),
        Joined::Waiting(message) => println!(
            "The org's root key's node holds the join for its owner. {message} This node asks again on its own, and with `agency sync`."
        ),
    }
    Ok(())
}

fn confirm_join(definition: &agency_proto::OrgDefinition) -> bool {
    crate::prompt::confirm(&format!(
        "Join the org \"{}\" ({})? The fingerprint of root key {} matches the link.",
        agency_proto::org::printable(&definition.label),
        definition.org,
        definition.root.account
    ))
}

#[cfg(test)]
mod tests {
    use super::revoked_words;
    use agency_core::invites::{OpenInvite, Withdrawn};
    use agency_proto::Role;

    fn withdrawn(held_join: Option<&str>) -> Withdrawn {
        Withdrawn {
            invite: OpenInvite {
                id: "3f9a0c2e51b7".into(),
                role: Role::Member,
                department: None,
                seat: None,
                expires_at: "2026-12-01T12:00:00Z".into(),
            },
            held_join: held_join.map(str::to_owned),
        }
    }

    #[test]
    fn a_withdrawal_says_what_it_did() {
        assert_eq!(
            revoked_words(&withdrawn(None)),
            "Withdrew the invite 3f9a0c2e51b7; a join with it is refused now."
        );
    }

    #[test]
    fn a_withdrawal_that_finds_a_held_join_names_it_and_says_how_to_refuse_it() {
        let words = revoked_words(&withdrawn(Some("h-1")));
        assert!(
            words.starts_with("Withdrew the invite 3f9a0c2e51b7;"),
            "{words}"
        );
        assert!(words.contains("waits for your signature: h-1."), "{words}");
        assert!(words.contains("Withdrawing signs nothing"), "{words}");
        assert!(
            words.contains("a later agency root-sign drops that join"),
            "{words}"
        );
        assert!(words.ends_with("agency root-sign --refuse h-1"), "{words}");
    }
}
