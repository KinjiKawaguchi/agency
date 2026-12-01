//! `agency mcp` (agency#1167): the MCP server of one agent of a team this node runs, over stdio. It opens no node: it
//! reads where the running node listens and calls it over loopback, as the node's owner, the way a client on this
//! machine does. A node that refuses local clients (`localClients: false`) cannot serve it.
use agency_adapters::files::DataDir;
use agency_core::ports::ConfigStore;
use agency_node::mcp::{Agent, LoopbackNode, NodeCalls, Server};
use agency_proto::Id;
use anyhow::{bail, ensure, Context, Result};
use clap::Args;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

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
    #[arg(long)]
    reads_numbers: bool,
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

pub async fn run(data: &DataDir, args: Mcp) -> Result<()> {
    let config = data.load_config().context("cannot read config.json")?;
    ensure!(
        config.local_clients,
        "this node refuses local clients (localClients is false), so the agents on its machine cannot use its tools; they wait for agent keys (agency#1167, step 2)"
    );
    let base = loopback_base(&config.listen)?;
    let node = LoopbackNode::new(base.clone()).map_err(anyhow::Error::msg)?;
    let about = node
        .get("/api/about")
        .await
        .map_err(|reason| anyhow::anyhow!("the node is not running at {base}: {reason}"))?;
    check_offers(&about.body["capabilities"], args.reads_numbers, &base)?;
    let agent = Agent {
        org: Id::parse(&args.org).map_err(anyhow::Error::msg)?,
        team: Id::parse(&args.team).map_err(anyhow::Error::msg)?,
        name: args.name,
    };
    let input = tokio::io::BufReader::new(tokio::io::stdin());
    serving(agent, node, args.reads_numbers)
        .serve(input, tokio::io::stdout())
        .await
        .context("stdio closed with an error")
}

#[cfg(test)]
mod tests {
    use super::{check_offers, loopback_base, serving, Mcp};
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
}
