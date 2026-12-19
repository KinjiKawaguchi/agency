//! `agency mcp` (agency#1167): the MCP server of one agent of a team this node runs, over stdio. It opens no node: it
//! reads where the running node listens and calls it over loopback, as the node's owner, the way a client on this
//! machine does. A node that refuses local clients (`localClients: false`) cannot serve it that way. With `--key`, each
//! call is signed with the agent's own key instead (docs/protocol.md, "Agent keys"), to the node at `--node` or, without
//! it, to the node of this data directory over loopback.
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::org_changes::UnitHolder;
use agency_node::mcp::{opening, Agent, HeldUnit, KeyedNode, LoopbackNode, NodeCalls, Server};
use agency_proto::client::node_id;
use agency_proto::{AccountKey, Id};
use anyhow::{bail, ensure, Context, Result};
use clap::Args;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Serves an agent's tools to its runtime over stdio, as an MCP server: ask the owner, read its requests, reply in
/// their threads, close them once answered, read the directory, answer a message (agency#1167, agency#1186). Put it in
/// the MCP config of each agent of a team this node runs, with that agent's own --as. Every process of this machine is
/// the node's owner, so --as names the agent and is no credential
#[derive(Args)]
pub struct Mcp {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
    /// The agent's name in the team: its name in the team's view (its runtime name)
    #[arg(long = "as")]
    name: String,
    /// Also give this agent the tools that read the org's numbers (funding_forecast): what the owner pays and how
    /// the work goes. Only for the agent that reviews the org, in its own MCP config
    #[arg(long, conflicts_with = "key")]
    reads_numbers: bool,
    /// Call the node with this agent key (the file `agency agent-key new` wrote) instead of as the node's owner over
    /// loopback: for an agent on another machine, or on a node that refuses local clients. The node's owner grants the
    /// key to this agent first (agency agent-key add)
    #[arg(long, value_name = "FILE")]
    key: Option<PathBuf>,
    /// The node that runs the team, by the URL it is configured with (its `url`), when it is not the node of this data
    /// directory
    #[arg(long, value_name = "URL", requires = "key")]
    node: Option<String>,
    /// The unit the root delegated to this agent (agency unit-key-set --agent): gives it change_org and
    /// set_budgets_and_targets, which sign each change below the unit with the key in --unit-key and send it to the
    /// root's node, which marks it, holds it for its owner or refuses it
    #[arg(long, requires = "unit_key")]
    unit: Option<String>,
    /// The file `agency unit-key-create --agent` wrote for this agent, read as --key is
    #[arg(long, value_name = "FILE", requires = "unit")]
    unit_key: Option<PathBuf>,
}

/// Where a client of this machine reaches a node that listens on `listen`: its loopback address for a node that
/// listens on every address or on loopback, and no other, since only a loopback client is admitted as local. An IPv6
/// one is reached as `localhost`, since the node takes a local request only with the `Host` `127.0.0.1:<port>` or
/// `localhost:<port>`.
pub fn loopback_base(listen: &str) -> Result<String> {
    let at: SocketAddr = listen.parse().with_context(|| {
        format!("config.json listens on {listen}, which is not an address and a port")
    })?;
    let host = match at.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() || ip.is_loopback() => Ipv4Addr::LOCALHOST.to_string(),
        IpAddr::V6(ip) if ip.is_unspecified() || ip.is_loopback() => "localhost".to_owned(),
        other => bail!(
            "the node listens on {other} only, not on loopback, so a client of this machine is not local there"
        ),
    };
    Ok(format!("http://{host}:{}", at.port()))
}

/// What the node's `about` must list for this server: the agent tools, and the funding forecast and the org's progress
/// for the agent that reads the org's numbers. A node that does not has not been updated and restarted since the command was.
fn check_offers(capabilities: &serde_json::Value, reads_numbers: bool, base: &str) -> Result<()> {
    let lists = |wanted: &str| {
        capabilities
            .as_array()
            .is_some_and(|names| names.iter().any(|name| name == wanted))
    };
    ensure!(
        lists("agentTools"),
        "the node at {base} does not offer agent tools (agentTools): update it and restart it"
    );
    for (capability, what) in [
        ("fundingForecast", "the funding forecast"),
        ("orgProgress", "the org's progress"),
    ] {
        ensure!(
            !reads_numbers || lists(capability),
            "the node at {base} does not offer {what} ({capability}): update it and restart it, or start this server without --reads-numbers"
        );
    }
    Ok(())
}

/// The server of `agent`, with the tools that read the org's numbers only when `reads_numbers` asked for them.
fn serving<N: NodeCalls>(agent: Agent, node: N, reads_numbers: bool) -> Server<N> {
    let server = Server::new(agent, node);
    if reads_numbers {
        server.reading_numbers()
    } else {
        server
    }
}

/// The unit `args` hold the delegated key of, if they name one.
fn held_unit(data: &DataDir, agent: &Agent, args: &Mcp) -> Result<Option<Arc<dyn UnitHolder>>> {
    let (Some(unit), Some(key_file)) = (&args.unit, &args.unit_key) else {
        return Ok(None);
    };
    let unit = Id::parse(unit).map_err(anyhow::Error::msg)?;
    let key = agent_key(key_file)?;
    let held =
        HeldUnit::new(opening(data.clone()), agent, unit, key).map_err(anyhow::Error::msg)?;
    Ok(Some(Arc::new(held)))
}

/// `server`, holding `unit` when there is one.
fn holding<N: NodeCalls>(server: Server<N>, unit: Option<Arc<dyn UnitHolder>>) -> Server<N> {
    match unit {
        Some(unit) => server.holding_unit(unit),
        None => server,
    }
}

pub async fn run(data: &DataDir, args: Mcp) -> Result<()> {
    let agent = Agent {
        org: Id::parse(&args.org).map_err(anyhow::Error::msg)?,
        team: Id::parse(&args.team).map_err(anyhow::Error::msg)?,
        name: args.name.clone(),
    };
    let unit = held_unit(data, &agent, &args)?;
    if let Some(key) = &args.key {
        let node = keyed_node(data, key, args.node.as_deref())?;
        let server = holding(Server::new(agent, node), unit).started().await;
        return serve(server.map_err(anyhow::Error::msg)?).await;
    }
    let config = data.load_config().context("cannot read config.json")?;
    ensure!(
        config.local_clients,
        "this node refuses local clients (localClients is false), so the agents on its machine reach its tools with keys of their own: make one with agency agent-key new, have the node's owner grant it, and start this server with --key"
    );
    let base = loopback_base(&config.listen)?;
    let node = LoopbackNode::new(base.clone()).map_err(anyhow::Error::msg)?;
    let about = node.get("/api/about").await.map_err(anyhow::Error::msg)?;
    check_offers(&about.body["capabilities"], args.reads_numbers, &base)?;
    serve(holding(serving(agent, node, args.reads_numbers), unit)).await
}

async fn serve<N: NodeCalls>(server: Server<N>) -> Result<()> {
    let input = tokio::io::BufReader::new(tokio::io::stdin());
    server
        .serve(input, tokio::io::stdout())
        .await
        .context("stdio closed with an error")
}

/// The node to call with the key in `key_file`: the one at `url`, or the node of `data` over loopback.
pub(crate) fn keyed_node(data: &DataDir, key_file: &Path, url: Option<&str>) -> Result<KeyedNode> {
    let key = agent_key(key_file)?;
    let (base, audience) = keyed_target(data, url)?;
    KeyedNode::new(base, audience, key).map_err(anyhow::Error::msg)
}

/// Where calls signed with a key go, and the audience they are signed for: the node at `url`, or the node of `data`
/// over loopback, each named by the id of the `url` it is configured with, which is the id it checks the audience
/// against (its loopback address is not).
fn keyed_target(data: &DataDir, url: Option<&str>) -> Result<(String, String)> {
    let (base, configured) = match url {
        Some(url) => (url.trim_end_matches('/').to_owned(), url.to_owned()),
        None => {
            let config = data
                .load_config()
                .context("cannot read config.json (or say --node)")?;
            (loopback_base(&config.listen)?, config.url)
        }
    };
    let audience = node_id(&configured).with_context(|| {
        format!("{configured} is not a node's URL (https, or http on loopback)")
    })?;
    Ok((base, audience))
}

/// The agent key in `path`: refused inside a git work tree, where it is one `git add` away from a repository, and read
/// as ssh reads a private key (`key_file`).
pub fn agent_key(path: &Path) -> Result<AccountKey> {
    let path = std::path::absolute(path)
        .with_context(|| format!("cannot make {} absolute", path.display()))?;
    if let Some(tree) = crate::agent_key_cli::work_tree_of(&path) {
        bail!(
            "{} is inside the git work tree {}, one `git add` away from a repository: move it out (agency agent-key new writes outside one)",
            path.display(),
            tree.display()
        );
    }
    let text = crate::key_file::read_private(&path)
        .with_context(|| format!("the agent key {} is not used", path.display()))?;
    AccountKey::from_encoded(&text)
        .with_context(|| format!("{} is not an agent key", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{agent_key, check_offers, keyed_target, loopback_base, serving, Mcp};
    use agency_node::mcp::{Agent, LoopbackNode};
    use agency_proto::Id;
    use clap::Parser;
    use serde_json::json;

    #[derive(Parser)]
    struct Command {
        #[command(flatten)]
        mcp: Mcp,
    }

    #[tokio::test]
    async fn the_flag_is_what_offers_an_agent_the_forecast_tool() {
        for (flags, offered) in [(vec![], false), (vec!["--reads-numbers"], true)] {
            let mut words = vec!["agency", "--org", "acme", "--team", "web", "--as", "lead"];
            words.extend(flags);
            let args = Command::try_parse_from(words).unwrap().mcp;
            let agent = Agent {
                org: Id::parse("acme").unwrap(),
                team: Id::parse("web").unwrap(),
                name: "lead".into(),
            };
            let node = LoopbackNode::new("http://127.0.0.1:9").unwrap();
            let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
            let answer = serving(agent, node, args.reads_numbers).handle(list).await;
            let tools = answer.unwrap()["result"]["tools"].clone();
            let names: Vec<&str> = tools
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect();
            assert_eq!(names.contains(&"funding_forecast"), offered, "{names:?}");
            assert_eq!(names.contains(&"org_progress"), offered, "{names:?}");
        }
    }

    #[test]
    fn a_node_that_lacks_what_the_server_needs_is_told_to_update() {
        let base = "http://127.0.0.1:4400";
        let old = json!(["agentTools"]);
        let forecast_only = json!(["agentTools", "fundingForecast"]);
        let new = json!(["agentTools", "fundingForecast", "orgProgress"]);
        assert!(check_offers(&old, false, base).is_ok());
        assert!(check_offers(&new, false, base).is_ok());
        assert!(check_offers(&new, true, base).is_ok());
        let refused = check_offers(&old, true, base).unwrap_err().to_string();
        assert!(
            refused.contains("fundingForecast") && refused.contains("update it"),
            "{refused}"
        );
        let refused = check_offers(&forecast_only, true, base)
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains("orgProgress") && refused.contains("update it"),
            "a node that has the forecast and not the progress: {refused}"
        );
        assert!(check_offers(&forecast_only, false, base).is_ok());
        for capabilities in [
            json!([]),
            json!(["fundingForecast", "orgProgress"]),
            json!({}),
            json!(null),
        ] {
            let refused = check_offers(&capabilities, false, base).unwrap_err();
            assert!(refused.to_string().contains("agentTools"), "{capabilities}");
        }
    }

    #[test]
    fn a_client_of_this_machine_reaches_the_node_on_loopback_only() {
        assert_eq!(
            loopback_base("127.0.0.1:4400").unwrap(),
            "http://127.0.0.1:4400"
        );
        assert_eq!(
            loopback_base("0.0.0.0:4400").unwrap(),
            "http://127.0.0.1:4400"
        );
        assert_eq!(loopback_base("[::]:4400").unwrap(), "http://localhost:4400");
        assert_eq!(loopback_base("[::1]:9").unwrap(), "http://localhost:9");
        assert!(loopback_base("192.168.1.2:4400").is_err());
        assert!(loopback_base("localhost").is_err());
    }

    #[test]
    fn a_key_is_never_given_with_the_numbers_and_a_node_only_with_a_key() {
        let parse = |flags: &[&str]| {
            let mut words = vec!["agency", "--org", "acme", "--team", "web", "--as", "lead"];
            words.extend(flags);
            Command::try_parse_from(words).map(|_| ())
        };
        assert!(parse(&["--key", "/k"]).is_ok());
        assert!(parse(&["--key", "/k", "--node", "https://work.example.com"]).is_ok());
        assert!(
            parse(&["--key", "/k", "--reads-numbers"]).is_err(),
            "the numbers are the owner's"
        );
        assert!(
            parse(&["--node", "https://work.example.com"]).is_err(),
            "a node needs a key"
        );
        assert!(parse(&["--unit", "dev", "--unit-key", "/u"]).is_ok());
        assert!(
            parse(&["--unit", "dev", "--unit-key", "/u", "--key", "/k"]).is_ok(),
            "a unit's key beside an agent key"
        );
        assert!(parse(&["--unit", "dev"]).is_err(), "a unit needs its key");
        assert!(
            parse(&["--unit-key", "/u"]).is_err(),
            "a key needs its unit"
        );
    }

    #[test]
    fn a_key_file_others_can_read_or_one_in_a_work_tree_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let key = agency_proto::AccountKey::from_seed([1; 32]);
        let write = |path: &std::path::Path, mode: u32| {
            std::fs::write(path, key.encoded() + "\n").unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let own = dir.path().join("own.key");
        write(&own, 0o600);
        assert_eq!(agent_key(&own).unwrap().public(), key.public());
        let open = dir.path().join("open.key");
        write(&open, 0o644);
        let said = format!("{:#}", agent_key(&open).unwrap_err());
        assert!(said.contains("chmod 600"), "{said}");
        let tree = dir.path().join("repo");
        std::fs::create_dir_all(tree.join(".git")).unwrap();
        let tracked = tree.join("agent.key");
        write(&tracked, 0o600);
        let said = agent_key(&tracked).unwrap_err().to_string();
        assert!(said.contains("git work tree"), "{said}");
        let not_a_key = dir.path().join("note.key");
        std::fs::write(&not_a_key, "hello").unwrap();
        std::fs::set_permissions(&not_a_key, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(agent_key(&not_a_key).is_err());
    }

    #[test]
    fn without_node_a_key_is_sent_on_loopback_and_signed_for_the_url_the_node_is_configured_with() {
        use agency_adapters::files::DataDir;
        use agency_core::config::{Account, NodeConfig};
        use agency_core::ports::ConfigStore;
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().join("node"));
        let account = Account {
            id: Id::parse("alice").unwrap(),
            label: "ALICE".into(),
        };
        let config = NodeConfig::new(
            "https://work.example.com",
            "127.0.0.1:4400",
            account,
            "scrum",
        );
        data.save_config(&config).unwrap();
        let (base, audience) = keyed_target(&data, None).unwrap();
        assert_eq!(base, "http://127.0.0.1:4400");
        assert_eq!(
            audience,
            agency_proto::client::node_id("https://work.example.com").unwrap()
        );

        let (base, audience) = keyed_target(&data, Some("https://other.example.com/")).unwrap();
        assert_eq!(base, "https://other.example.com");
        assert_eq!(
            audience,
            agency_proto::client::node_id("https://other.example.com/").unwrap()
        );
    }
}
