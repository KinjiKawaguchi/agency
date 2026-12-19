//! `agency agent-key`: agent keys (agency#1167, step 2). `new` makes a key where the agent runs and writes its private
//! half to a file only that account reads, outside any git work tree; `add`, `list` and `revoke` are the node owner's
//! commands on the node that runs the agent's team, and keep the grants in `agent-keys.json`. None of them needs a
//! running node or the account key, and none prints a private key.
use agency_adapters::files::DataDir;
use agency_adapters::root_keys::config_dir;
use agency_core::agent_keys::{self, AgentKeyGrant, NewGrant, DEFAULT_DAYS, MAX_DAYS, MIN_PREFIX};
use agency_core::ports::{AgentKeyStore, OrgStore};
use agency_proto::clock::OffsetDateTime;
use agency_proto::org::SignedOrg;
use agency_proto::{AccountKey, Id, PublicKey};
use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, Subcommand};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum AgentKeyCommand {
    /// Makes a key for an agent, on the machine the agent runs on: writes its private half to a file only you can
    /// read (by default under $XDG_CONFIG_HOME/agency/agent-keys, never inside a git work tree) and prints its public
    /// half, for the owner of the team's node to grant with `agency agent-key add`
    New(NewArgs),
    /// Grants a key to one agent of a team this node runs, for that agent's own tools, until it expires
    Add(AddArgs),
    /// Lists the keys granted on this node: fingerprint, agent, state, expiry, and when and from where each was last used
    List,
    /// Revokes a grant at once, named by its fingerprint or its first 8 hex characters or more
    Revoke(RevokeArgs),
    /// Writes one agent message to an agent of another team with an agent key's file, as the tool `message_agent` does, and prints what the tool says: exit 0 when the node took or queued it, 1 when it was refused or the text or key is not usable, 2 when the node was not reached, 3 when the node took the call and did not answer
    SendMessage(crate::agent_message_cli::SendMessageArgs),
    /// Signs a reader's PASS on one commit of a pull request with the reader's agent key and prints the line to post:
    /// `PASS (<name>) at <commit> sig:<signature>`. It needs no data directory and no node
    SignVerdict(crate::agent_verdict_cli::SignVerdictArgs),
    /// Checks a line `sign-verdict` printed against the reader's public key, the org, repository, pull request and
    /// commit: exit 0 when the key signed that PASS for that commit, 1 and the reason when it did not
    VerifyVerdict(crate::agent_verdict_cli::VerifyVerdictArgs),
}

#[derive(Args)]
pub struct NewArgs {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The agent's name in its team
    #[arg(long = "as", value_name = "NAME")]
    name: String,
    /// Where to write the private key, instead of the default; refused inside a git work tree, and if the file exists
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
}

#[derive(Args)]
pub struct AddArgs {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The agent's name in its team
    #[arg(long = "as", value_name = "NAME")]
    name: String,
    /// The key's public half, as `agency agent-key new` printed it
    #[arg(long, value_name = "PUBLIC_KEY")]
    key: String,
    /// How many days the grant lasts
    #[arg(long, default_value_t = DEFAULT_DAYS, value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_DAYS)))]
    days: u32,
    /// An address (203.0.113.7) or a network (203.0.113.0/24, 2001:db8::/48) the grant takes calls from, as the node sees the
    /// caller; repeat it for more, at most 16. Without it, the grant takes calls from anywhere
    #[arg(long = "from", value_name = "ADDRESS")]
    from: Vec<String>,
}

#[derive(Args)]
pub struct RevokeArgs {
    /// The grant's fingerprint, or its first 8 hex characters or more
    fingerprint: String,
}

/// What a grant leaves open, said wherever a grant is made or listed.
const HOLDER_NOTE: &str = "A grant holds for whoever has the key file, whatever session it was made for: revoke it when the agent's work ends (agency agent-key revoke <fingerprint>).";

fn id(raw: &str) -> Result<Id> {
    Id::parse(raw).map_err(anyhow::Error::msg)
}

/// `agency agent-key new`, which needs no data directory: the agent's machine may run no node.
pub fn new_key(args: &NewArgs) -> Result<()> {
    let (org, team) = (id(&args.org)?, id(&args.team)?);
    agency_proto::agent_tools::check_name("the agent's name", &args.name)
        .map_err(anyhow::Error::msg)?;
    let stem = format!("{org}-{team}-{}", args.name);
    let (key, path) = write_key_file("agent-keys", &stem, &args.name, args.out.as_deref())?;
    let public = String::from(key.public());
    println!(
        "Wrote the agent's private key to {} (only you can read it).",
        path.display()
    );
    println!("Its public key: {public}");
    println!("The owner of the node that runs {org}/{team} grants it with:");
    println!(
        "  agency agent-key add --org {org} --team {team} --as {} --key {public}",
        args.name
    );
    Ok(())
}

/// Makes a key and writes its private half to a file only this account reads: `out`, or `stem.key` in `dir_name` under
/// the configuration directory (made private), never inside a git work tree and never over a file. `name` is what the
/// default file name is made of, and what the refusal names when it cannot be a file name.
pub(crate) fn write_key_file(
    dir_name: &str,
    stem: &str,
    name: &str,
    out: Option<&Path>,
) -> Result<(AccountKey, PathBuf)> {
    let path = match out {
        Some(out) => std::path::absolute(out)
            .with_context(|| format!("cannot make {} absolute", out.display()))?,
        None if is_file_name(name) => config_dir(dir_name)
            .map_err(anyhow::Error::msg)?
            .join(format!("{stem}.key")),
        None => {
            bail!("the name {name} cannot be a file name: say where to write the key with --out")
        }
    };
    if let Some(tree) = work_tree_of(&path) {
        bail!(
            "{} is inside the git work tree {}, one `git add` away from a repository: write the key elsewhere",
            path.display(),
            tree.display()
        );
    }
    if out.is_none() {
        private_dir(path.parent().expect("the default directory"))?;
    }
    let key = AccountKey::generate();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| file.write_all((key.encoded() + "\n").as_bytes()))
        .with_context(|| format!("cannot write the key to {}", path.display()))?;
    Ok((key, path))
}

/// The key a file holds, as `write_key_file` wrote it; a file other users can read is refused.
pub(crate) fn read_key_file(path: &Path) -> Result<AccountKey> {
    let mode = fs::metadata(path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        bail!(
            "{} can be read by other users: run `chmod 600 {}` first",
            path.display(),
            path.display()
        );
    }
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    AccountKey::from_encoded(text.trim())
        .ok_or_else(|| anyhow!("{} does not hold a key", path.display()))
}

/// Whether `name` can stand in a file name as it is: letters, digits, `-`, `_` and `.`, not first.
fn is_file_name(name: &str) -> bool {
    !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Makes `dir` and the directories above it that are missing, readable by this user only, and sets `dir` to 0700.
fn private_dir(dir: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .and_then(|()| fs::set_permissions(dir, fs::Permissions::from_mode(0o700)))
        .with_context(|| format!("cannot make {}", dir.display()))
}

/// The git work tree `path` would be written into, if any: the nearest directory above it that holds `.git` (a
/// directory, or the file of a linked work tree), looked for from the nearest one that exists, links resolved.
pub(crate) fn work_tree_of(path: &Path) -> Option<PathBuf> {
    let existing = path.ancestors().skip(1).find(|dir| dir.exists())?;
    let existing = existing.canonicalize().ok()?;
    existing
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// `agency agent-key add`, `list` and `revoke`, on this node's data directory.
pub fn run(data: &DataDir, command: &AgentKeyCommand) -> Result<()> {
    let now = OffsetDateTime::now_utc();
    match command {
        AgentKeyCommand::New(args) => new_key(args),
        AgentKeyCommand::Add(args) => add(data, args, now),
        AgentKeyCommand::List => list(data, now),
        AgentKeyCommand::SendMessage(_)
        | AgentKeyCommand::SignVerdict(_)
        | AgentKeyCommand::VerifyVerdict(_) => {
            bail!("this command is run before the data directory is read")
        }
        AgentKeyCommand::Revoke(args) => {
            let revoked = agent_keys::revoke_grant(data, &args.fingerprint, now)
                .map_err(|error| anyhow!(error.message))?;
            let grant = &revoked.grant;
            println!(
                "Revoked the key {} of {} of {}/{} ({}).",
                grant.fingerprint(),
                grant.participant,
                grant.org,
                grant.team,
                grant.revoked_at.as_deref().unwrap_or_default()
            );
            suspend_delegations(data, grant)?;
            if let Some(error) = &revoked.unmarked {
                eprintln!(
                    "The requests this key filed are not marked as filed with a revoked key: agent-asks.json could not be updated ({}). Fix or delete that file, then run this revoke again.",
                    error.message
                );
            }
            Ok(())
        }
    }
}

/// Whether one of `orgs` has an agent-held delegation whose key is `key`.
fn has_delegation_of_key(orgs: &[SignedOrg], key: &PublicKey) -> bool {
    orgs.iter().any(|doc| {
        doc.body
            .root
            .agent_delegations
            .iter()
            .any(|one| &one.public_key == key)
    })
}

/// A revoked grant's key may also be the key of an agent-held delegation of a unit (agency#2024), which the grant does
/// not end: on the root's node the delegation is suspended too, on another node it is said to go on. The node is opened
/// only when an org this node holds has such a delegation.
fn suspend_delegations(data: &DataDir, grant: &AgentKeyGrant) -> Result<()> {
    if !has_delegation_of_key(
        &data.read_orgs().map_err(|error| anyhow!(error.message))?,
        &grant.public_key,
    ) {
        return Ok(());
    }
    let opened = agency_node::open(data.clone(), agency_node::Overrides::default())?;
    let held =
        agency_core::unit_delegations::suspend_delegations_of_key(&opened.node, &grant.public_key)
            .map_err(|error| anyhow!(error.message))?;
    for one in held {
        if one.is_suspended {
            println!(
                "The key is also the key of {} for unit {} of org {}: this node, the root's, marks no version of it now (`agency unit-key-resume` lets it again).",
                one.agent, one.unit, one.org
            );
        } else {
            println!(
                "The key is also the key of {} for unit {} of org {}: that delegation goes on until the root's node suspends or removes it.",
                one.agent, one.unit, one.org
            );
        }
    }
    Ok(())
}

fn add(data: &DataDir, args: &AddArgs, now: OffsetDateTime) -> Result<()> {
    let public_key =
        PublicKey::try_from(args.key.clone()).map_err(|error| anyhow!("--key: {error}"))?;
    let new = NewGrant {
        org: id(&args.org)?,
        team: id(&args.team)?,
        participant: args.name.clone(),
        public_key,
        days: args.days,
        callers: args.from.clone(),
    };
    let grant = agent_keys::add_grant(data, new, now).map_err(|error| anyhow!(error.message))?;
    println!(
        "Granted the key {} to {} of {}/{} until {}, for calls from {}.",
        grant.fingerprint(),
        grant.participant,
        grant.org,
        grant.team,
        grant.expires_at,
        from_words(&grant.callers)
    );
    println!("{HOLDER_NOTE}");
    Ok(())
}

fn list(data: &DataDir, now: OffsetDateTime) -> Result<()> {
    let grants = data.agent_keys().map_err(|error| anyhow!(error.message))?;
    if grants.is_empty() {
        println!("No agent keys are granted on this node.");
        return Ok(());
    }
    let header = [
        "FINGERPRINT",
        "TEAM",
        "AGENT",
        "STATE",
        "EXPIRES",
        "LAST USED",
        "LAST CALLER",
        "FROM",
    ]
    .map(str::to_owned)
    .to_vec();
    let rows: Vec<Vec<String>> = std::iter::once(header)
        .chain(grants.iter().map(|grant| row(grant, now)))
        .collect();
    for line in aligned(&rows) {
        println!("{line}");
    }
    println!("{HOLDER_NOTE}");
    Ok(())
}

/// One grant's columns, its fingerprint cut to `MIN_PREFIX * 2` characters, enough for `revoke`.
fn row(grant: &AgentKeyGrant, now: OffsetDateTime) -> Vec<String> {
    vec![
        grant.fingerprint()[..MIN_PREFIX * 2].to_owned(),
        format!("{}/{}", grant.org, grant.team),
        grant.participant.clone(),
        grant.state(now).word().to_owned(),
        grant.expires_at.clone(),
        grant.last_used_at.clone().unwrap_or_else(|| "-".into()),
        grant.last_caller.clone().unwrap_or_else(|| "-".into()),
        match grant.callers.is_empty() {
            true => "anywhere".into(),
            false => grant.callers.join(","),
        },
    ]
}

/// Where a grant takes calls from, in a sentence.
fn from_words(callers: &[String]) -> String {
    match callers.is_empty() {
        true => "anywhere".into(),
        false => callers.join(", "),
    }
}

/// The rows with each column padded to its widest cell.
fn aligned(rows: &[Vec<String>]) -> Vec<String> {
    let widths: Vec<usize> = (0..rows[0].len())
        .map(|column| {
            rows.iter()
                .map(|row| row[column].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .zip(&widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            cells.join("  ").trim_end().to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_inside_a_work_tree_is_found_from_the_nearest_directory_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("repo");
        fs::create_dir_all(tree.join(".git")).unwrap();
        let linked = dir.path().join("linked");
        fs::create_dir_all(&linked).unwrap();
        fs::write(linked.join(".git"), "gitdir: elsewhere\n").unwrap();
        let tree = tree.canonicalize().unwrap();
        assert_eq!(work_tree_of(&tree.join("a.key")), Some(tree.clone()));
        assert_eq!(
            work_tree_of(&tree.join("not/made/yet/a.key")),
            Some(tree.clone()),
            "from a directory not made yet"
        );
        assert_eq!(
            work_tree_of(&linked.join("a.key")),
            Some(linked.canonicalize().unwrap()),
            "a linked work tree's .git is a file"
        );
        assert_eq!(work_tree_of(&dir.path().join("free/a.key")), None);
    }

    #[test]
    fn a_key_file_is_written_for_its_owner_alone_once_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.key");
        let (key, written) =
            write_key_file("unit-agent-keys", "acme-dev-scout", "scout", Some(&path)).unwrap();
        assert_eq!(written, path);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(read_key_file(&path).unwrap().public(), key.public());
        let again = write_key_file("unit-agent-keys", "acme-dev-scout", "scout", Some(&path));
        assert!(again.is_err(), "never over a file");
        assert_eq!(
            read_key_file(&path).unwrap().public(),
            key.public(),
            "and the file is as it was"
        );
    }

    #[test]
    fn a_key_file_other_users_can_read_or_that_holds_no_key_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.key");
        fs::write(&path, "not a key\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(read_key_file(&path)
            .unwrap_err()
            .to_string()
            .contains("does not hold a key"));
        let (key, written) =
            write_key_file("d", "s", "n", Some(&dir.path().join("b.key"))).unwrap();
        fs::set_permissions(&written, fs::Permissions::from_mode(0o640)).unwrap();
        let refused = read_key_file(&written).unwrap_err().to_string();
        assert!(refused.contains("can be read by other users"), "{refused}");
        for mode in [0o604, 0o660, 0o666] {
            fs::set_permissions(&written, fs::Permissions::from_mode(mode)).unwrap();
            assert!(read_key_file(&written).is_err(), "{mode:o}");
        }
        fs::set_permissions(&written, fs::Permissions::from_mode(0o400)).unwrap();
        assert_eq!(
            read_key_file(&written).unwrap().public(),
            key.public(),
            "read-only for its owner is fine"
        );
    }

    #[test]
    fn a_key_is_never_written_inside_a_work_tree_or_under_a_name_that_is_not_a_file_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("repo/.git")).unwrap();
        let inside = dir.path().join("repo/a.key");
        let refused = write_key_file("d", "s", "n", Some(&inside))
            .unwrap_err()
            .to_string();
        assert!(refused.contains("git work tree"), "{refused}");
        assert!(!inside.exists());
        let refused = write_key_file("d", "s", "a/b", None)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("cannot be a file name"), "{refused}");
    }

    #[test]
    fn a_delegation_is_found_by_its_key_among_the_orgs_this_node_holds() {
        use agency_proto::agent_unit_keys::AgentDelegation;
        use agency_proto::org::{OrgDefinition, Root};
        use agency_proto::signed::Kind;
        let (root_key, agent_key) = (
            AccountKey::from_seed([1; 32]),
            AccountKey::from_seed([3; 32]),
        );
        let id = |text: &str| Id::try_from(text.to_owned()).unwrap();
        let mut root = Root::new(id("alice"), root_key.public());
        root.agent_delegations = vec![AgentDelegation::new(
            id("ops"),
            id("scout"),
            agent_key.public(),
        )];
        let body = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        );
        let held = agency_proto::Signed::sign(Kind::Org, body, id("alice"), &root_key).unwrap();
        let orgs = std::slice::from_ref(&held);
        assert!(has_delegation_of_key(orgs, &agent_key.public()));
        assert!(
            !has_delegation_of_key(orgs, &root_key.public()),
            "another key"
        );
        assert!(!has_delegation_of_key(&[], &agent_key.public()), "no org");
    }
}
