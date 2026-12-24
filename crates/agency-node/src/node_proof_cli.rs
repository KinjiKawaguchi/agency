//! `agency node-proof`: the root says which key a node proves its calls with, and whether its teams ask for the proof.
use crate::unit_cli::confirm;
use agency_core::{node_proofs, Node};
use agency_proto::org_nodes::{NodeProof, NodeProofMode};
use agency_proto::{Id, PublicKey};
use anyhow::Result;
use clap::{Args, ValueEnum};

/// Sets whether the teams of a node ask it for its proof on the calls that change their work, and by which key, in the
/// org's signed definition; with --off they ask for none (on the root key's node)
#[derive(Args)]
pub struct NodeProofSet {
    #[arg(long)]
    org: String,
    /// The node's origin, as the teams it runs name it
    #[arg(long)]
    node: String,
    /// `warn` takes a call without a proof that holds and says so; `require` refuses it
    #[arg(
        long,
        value_enum,
        required_unless_present = "off",
        conflicts_with = "off"
    )]
    mode: Option<Mode>,
    /// The node's key, as `agency runtime-proof-key` prints it on that node; give a second one while the key is replaced
    #[arg(long = "key", required_unless_present = "off", conflicts_with = "off")]
    keys: Vec<String>,
    /// The node's name, needed when the org does not describe the node yet
    #[arg(long)]
    label: Option<String>,
    /// Asks for no proof
    #[arg(long)]
    off: bool,
    /// Signs without asking
    #[arg(long)]
    yes: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Warn,
    Require,
}

impl From<Mode> for NodeProofMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Warn => Self::Warn,
            Mode::Require => Self::Require,
        }
    }
}

pub fn node_proof(node: &Node, args: NodeProofSet) -> Result<()> {
    let org = Id::parse(&args.org).map_err(anyhow::Error::msg)?;
    let keys = args
        .keys
        .into_iter()
        .map(|key| PublicKey::try_from(key).map_err(|error| anyhow::anyhow!("--key: {error}")))
        .collect::<Result<Vec<_>>>()?;
    let proof = args.mode.map(|mode| NodeProof::new(mode.into(), keys));
    match &proof {
        Some(proof) => {
            println!(
                "Teams of node {} ask it for its proof ({}), signed by:",
                args.node,
                proof.mode.name()
            );
            for key in &proof.keys {
                println!("  {}", key.encoded());
            }
        }
        None => println!("Teams of node {} ask it for no proof.", args.node),
    }
    confirm(args.yes)?;
    let doc = node_proofs::set(node, &org, &args.node, args.label, proof)?;
    println!("Changed org {org} (version {})", doc.body.version);
    Ok(())
}
