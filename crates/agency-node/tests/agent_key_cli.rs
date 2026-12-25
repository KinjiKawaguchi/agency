//! `agency agent-key` (agency#1167, step 2): an agent's key is made where the agent runs, written outside any git work
//! tree and readable by its user only; the owner of the team's node grants its public half to one agent of a team the
//! node runs, lists the grants, and revokes one. alice's node runs `acme/app`; the commands run on its data directory
//! beside the running node.
mod common;

use agency_core::unit_delegations::{set_agent_delegation, whole_unit};
use agency_proto::agent_unit_keys::AgentDelegation;
use common::agent_unit::{acme, nested_org};
use common::{agency_in, alice, id};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Runs `agency <args>` on `dir`, off the async runtime: whether it succeeded, and what it printed and said.
async fn agency(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let mut command = agency_in(dir);
    command.args(args);
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The public key `agency agent-key new` printed.
fn public_key_in(printed: &str) -> String {
    printed
        .lines()
        .find_map(|line| line.strip_prefix("Its public key: "))
        .expect("the public key is printed")
        .to_owned()
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn grants(dir: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("agent-keys.json")).unwrap()).unwrap()
}

const NEW: [&str; 8] = [
    "agent-key",
    "new",
    "--org",
    "acme",
    "--team",
    "app",
    "--as",
    "dev",
];

#[tokio::test]
async fn a_key_made_for_an_agent_is_granted_listed_and_revoked_by_the_node_owner() {
    let (alice, _) = alice().await;
    let dir = alice.data_dir();
    let config = dir.with_file_name("node-config");
    let keys = config.join("agency/agent-keys");
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (is_made, printed, said) = agency(&dir, &NEW).await;
    assert!(is_made, "{said}");
    let file = keys.join("acme-app-dev.key");
    assert_eq!(mode(&file), 0o600, "only its user reads the key");
    assert_eq!(mode(&keys), 0o700, "nor lists the directory");
    let public = public_key_in(&printed);
    assert!(
        printed.contains(&format!(
            "agency agent-key add --org acme --team app --as dev --key {public}"
        )),
        "{printed}"
    );
    let private = std::fs::read_to_string(&file).unwrap();
    assert!(
        !printed.contains(private.trim()),
        "the private key is never printed"
    );
    let (is_made_again, _, said) = agency(&dir, &NEW).await;
    assert!(!is_made_again, "an existing key file is never replaced");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), private, "{said}");

    let add = |team: &'static str, key: String, days: &'static str| {
        let dir = dir.clone();
        async move {
            agency(
                &dir,
                &[
                    "agent-key",
                    "add",
                    "--org",
                    "acme",
                    "--team",
                    team,
                    "--as",
                    "dev",
                    "--key",
                    &key,
                    "--days",
                    days,
                ],
            )
            .await
        }
    };
    let (is_granted, printed, said) = add("app", public.clone(), "30").await;
    assert!(is_granted, "{said}");
    assert!(
        printed.contains("revoke it when the agent's work ends"),
        "{printed}"
    );
    let kept = grants(&dir);
    assert_eq!(kept.as_array().unwrap().len(), 1);
    assert_eq!(kept[0]["publicKey"], public.as_str());
    assert_eq!(kept[0]["participant"], "dev");
    assert!(kept[0].get("revokedAt").is_none());

    let (is_granted_twice, _, said) = add("app", public.clone(), "30").await;
    assert!(!is_granted_twice);
    assert!(said.contains("granted already"), "{said}");
    let (is_granted_elsewhere, _, said) = add("web", public.clone(), "30").await;
    assert!(!is_granted_elsewhere);
    assert!(said.contains("this node runs no team acme/web"), "{said}");
    let (is_granted_too_long, _, _) = add("app", public.clone(), "366").await;
    assert!(!is_granted_too_long, "365 days at most");

    let fingerprint = agency_proto::PublicKey::try_from(public.clone())
        .unwrap()
        .fingerprint();
    let (is_listed, printed, _) = agency(&dir, &["agent-key", "list"]).await;
    assert!(is_listed);
    let line = printed
        .lines()
        .find(|line| line.starts_with(&fingerprint[..16]))
        .unwrap_or_else(|| panic!("{printed}"));
    assert!(
        line.contains("acme/app") && line.contains("dev") && line.contains("active"),
        "{line}"
    );
    assert!(
        printed.contains("whatever session it was made for"),
        "{printed}"
    );

    let (is_revoked, printed, said) =
        agency(&dir, &["agent-key", "revoke", &fingerprint[..8]]).await;
    assert!(is_revoked, "{said}");
    assert!(printed.contains(&fingerprint), "{printed}");
    assert!(said.is_empty(), "the requests marked: {said}");
    assert!(grants(&dir)[0]["revokedAt"].is_string());
    let (_, printed, _) = agency(&dir, &["agent-key", "list"]).await;
    assert!(printed.contains("revoked"), "{printed}");
}

#[tokio::test]
async fn a_key_is_never_written_inside_a_git_work_tree() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("checkout");
    std::fs::create_dir_all(tree.join(".git")).unwrap();
    std::fs::create_dir_all(tree.join("src")).unwrap();
    let out = tree.join("src/dev.key");
    let mut args = NEW.to_vec();
    let out_text = out.to_str().unwrap().to_owned();
    args.extend(["--out", &out_text]);
    let (is_made, _, said) = agency(&dir.path().join("node"), &args).await;
    assert!(!is_made);
    assert!(said.contains("inside the git work tree"), "{said}");
    assert!(!out.exists());

    let config = dir.path().join("node-config");
    std::fs::create_dir_all(config.join(".git")).unwrap();
    let (is_made, _, said) = agency(&dir.path().join("node"), &NEW).await;
    assert!(
        !is_made,
        "nor where the default place is in one (a dotfiles repository)"
    );
    assert!(said.contains("inside the git work tree"), "{said}");
    assert!(!config.join("agency").exists());
}

#[tokio::test]
async fn a_name_that_cannot_be_a_file_name_needs_out() {
    let dir = tempfile::tempdir().unwrap();
    let node = dir.path().join("node");
    let mut args = NEW.to_vec();
    args[7] = "../../escaped";
    let (is_made, _, said) = agency(&node, &args).await;
    assert!(!is_made);
    assert!(said.contains("--out"), "{said}");
    assert!(!dir.path().join("node-config").exists());
    assert!(!dir.path().join("escaped.key").exists());
}

#[tokio::test]
async fn a_grants_file_that_does_not_parse_is_neither_read_as_no_grants_nor_written_over() {
    let (alice, _) = alice().await;
    let dir = alice.data_dir();
    std::fs::write(dir.join("agent-keys.json"), "not json").unwrap();
    let key = agency_proto::AccountKey::from_seed([7; 32]).public();
    let (is_granted, _, said) = agency(
        &dir,
        &[
            "agent-key",
            "add",
            "--org",
            "acme",
            "--team",
            "app",
            "--as",
            "dev",
            "--key",
            &String::from(key),
        ],
    )
    .await;
    assert!(!is_granted, "{said}");
    assert!(said.contains("agent-keys.json"), "{said}");
    assert_eq!(
        std::fs::read_to_string(dir.join("agent-keys.json")).unwrap(),
        "not json"
    );
    let (is_listed, _, _) = agency(&dir, &["agent-key", "list"]).await;
    assert!(!is_listed);
}

/// A leaked key is revoked even when the record of the requests it filed does not parse: the grant is what stops the
/// key, and the command says the requests are not marked.
#[tokio::test]
async fn a_key_is_revoked_when_the_record_of_its_requests_does_not_parse() {
    let (alice, _) = alice().await;
    let dir = alice.data_dir();
    let key = agency_proto::AccountKey::from_seed([7; 32]).public();
    let fingerprint = key.fingerprint();
    let (is_granted, _, said) = agency(
        &dir,
        &[
            "agent-key",
            "add",
            "--org",
            "acme",
            "--team",
            "app",
            "--as",
            "dev",
            "--key",
            &String::from(key),
        ],
    )
    .await;
    assert!(is_granted, "{said}");
    std::fs::write(dir.join("agent-asks.json"), "not json").unwrap();

    let (is_revoked, printed, said) =
        agency(&dir, &["agent-key", "revoke", &fingerprint[..8]]).await;
    assert!(is_revoked, "{said}");
    assert!(printed.contains(&fingerprint), "{printed}");
    assert!(grants(&dir)[0]["revokedAt"].is_string());
    assert!(
        said.contains("not marked") && said.contains("agent-asks.json"),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("agent-asks.json")).unwrap(),
        "not json",
        "left for the owner to fix"
    );
}

#[tokio::test]
async fn a_grant_says_where_it_takes_calls_from_when_it_is_made_and_listed() {
    let (alice, _) = alice().await;
    let dir = alice.data_dir();
    let keys = dir.with_file_name("agent-keys");
    std::fs::create_dir_all(&keys).unwrap();
    let mut publics = Vec::new();
    for out in ["pinned.key", "open.key"] {
        let out = keys.join(out);
        let mut args = NEW.to_vec();
        let out_text = out.to_str().unwrap().to_owned();
        args.extend(["--out", &out_text]);
        let (is_made, printed, said) = agency(&dir, &args).await;
        assert!(is_made, "{said}");
        publics.push(public_key_in(&printed));
    }
    let add = |key: &str, from: &[&'static str]| {
        let mut args = [
            "agent-key",
            "add",
            "--org",
            "acme",
            "--team",
            "app",
            "--as",
            "dev",
            "--key",
            key,
        ]
        .map(str::to_owned)
        .to_vec();
        for entry in from {
            args.extend(["--from".to_owned(), (*entry).to_owned()]);
        }
        let dir = dir.clone();
        async move {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            agency(&dir, &args).await
        }
    };
    let (is_granted, printed, said) = add(&publics[0], &["203.0.113.9/24", "2001:db8::1"]).await;
    assert!(is_granted, "{said}");
    assert!(
        printed.contains(", for calls from 203.0.113.0/24, 2001:db8::1."),
        "the addresses as the grant keeps them: {printed}"
    );
    let (is_granted, printed, said) = add(&publics[1], &[]).await;
    assert!(is_granted, "{said}");
    assert!(printed.contains(", for calls from anywhere."), "{printed}");

    let (is_listed, printed, _) = agency(&dir, &["agent-key", "list"]).await;
    assert!(is_listed);
    let last_column = |public: &str| {
        let fingerprint = agency_proto::PublicKey::try_from(public.to_owned())
            .unwrap()
            .fingerprint();
        let line = printed
            .lines()
            .find(|line| line.starts_with(&fingerprint[..16]))
            .unwrap_or_else(|| panic!("{printed}"));
        line.split_whitespace().last().unwrap().to_owned()
    };
    assert_eq!(last_column(&publics[0]), "203.0.113.0/24,2001:db8::1");
    assert_eq!(last_column(&publics[1]), "anywhere");
    assert!(
        printed.lines().next().unwrap().trim_end().ends_with("FROM"),
        "{printed}"
    );
}

/// A key that is also the key of an agent-held delegation of a unit (agency#2024): the grant's revoke does not end the
/// delegation, and says so. The command's node holds no root key (a test cannot give a process one), so it is the
/// message of a node that is not the root's; `suspend_delegations_of_key` is tested on the root's node in
/// `agent_unit_delegations`.
#[tokio::test]
async fn revoking_a_grant_whose_key_holds_a_delegation_says_the_delegation_goes_on_off_the_root_node(
) {
    let alice = nested_org().await;
    let dir = alice.data_dir();
    let config = dir.with_file_name("node-config");
    std::fs::create_dir_all(config.join("agency/agent-keys")).unwrap();
    let (is_made, printed, said) = agency(&dir, &NEW).await;
    assert!(is_made, "{said}");
    let public = public_key_in(&printed);
    let key = agency_proto::PublicKey::try_from(public.clone()).unwrap();
    let (units, agents) = whole_unit(&common::agent_unit::current(&alice).body, &id("dev"));
    set_agent_delegation(
        &alice.node,
        &acme(),
        AgentDelegation::new(id("dev"), id("scout"), key.clone()).with_reach(units, agents, vec![]),
    )
    .unwrap();
    let (is_granted, _, said) = agency(
        &dir,
        &[
            "agent-key",
            "add",
            "--org",
            "acme",
            "--team",
            "app",
            "--as",
            "dev",
            "--key",
            &public,
        ],
    )
    .await;
    assert!(is_granted, "{said}");
    assert!(
        alice
            .node
            .store()
            .suspended_unit_keys(&acme())
            .unwrap()
            .is_empty(),
        "granting suspends nothing"
    );
    let (is_revoked, printed, said) =
        agency(&dir, &["agent-key", "revoke", &key.fingerprint()[..8]]).await;
    assert!(is_revoked, "{said}");
    assert!(
        printed.contains("The key is also the key of scout for unit dev of org acme: that delegation goes on until the root's node suspends or removes it."),
        "{printed}"
    );
    assert!(
        alice
            .node
            .store()
            .suspended_unit_keys(&acme())
            .unwrap()
            .is_empty(),
        "a node that is not the root's marks and suspends nothing"
    );
}
