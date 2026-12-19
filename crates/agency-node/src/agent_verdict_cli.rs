//! `agency agent-key sign-verdict` and `verify-verdict` (agency#4354): a reader's `PASS` on one head of a pull request,
//! signed with the reader's agent key on the reader's machine, and checked on the merge machine with the reader's public
//! key. Neither reads the data directory or needs a running node. The key file is read under the rules `agency mcp
//! --key` applies and is never printed.
use agency_proto::verdict::{Verdict, PASS};
use agency_proto::PublicKey;
use anyhow::{anyhow, Context, Result};
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct SignVerdictArgs {
    #[arg(long)]
    org: String,
    /// The reader's name, as it is written in the line
    #[arg(long = "as", value_name = "NAME")]
    name: String,
    /// The reader's agent key file
    #[arg(long, value_name = "FILE")]
    key: PathBuf,
    /// The repository's name, without its owner
    #[arg(long)]
    repo: String,
    #[arg(long)]
    pr: u64,
    /// The whole head of the pull request: 40 lowercase hex characters
    #[arg(long)]
    head: String,
    /// The verdict: only PASS is signed
    #[arg(long, value_parser = [PASS])]
    verdict: String,
}

#[derive(Args)]
pub struct VerifyVerdictArgs {
    /// The reader's public key, as `agency agent-key new` printed it
    #[arg(long, value_name = "KEY")]
    public_key: String,
    #[arg(long)]
    org: String,
    #[arg(long)]
    repo: String,
    #[arg(long)]
    pr: u64,
    #[arg(long)]
    head: String,
    /// The line of the comment: `PASS (<name>) at <head> sig:<signature>`
    #[arg(long)]
    line: String,
}

/// Prints the line to post: `PASS (<name>) at <head> sig:<signature>`.
pub fn sign(args: &SignVerdictArgs) -> Result<()> {
    let verdict =
        Verdict::pass(&args.org, &args.repo, args.pr, &args.head).map_err(|why| anyhow!(why))?;
    let key = crate::mcp_cli::agent_key(&args.key)?;
    let line = verdict
        .line(&args.name, &verdict.sign(&key))
        .map_err(|why| anyhow!(why))?;
    println!("{line}");
    Ok(())
}

/// Exits 0 when `line` is a `PASS` that the key signed for this org, repository, pull request and head, and 1 with the
/// reason otherwise.
pub fn verify(args: &VerifyVerdictArgs) -> Result<()> {
    let key = PublicKey::try_from(args.public_key.clone())
        .map_err(|why| anyhow!("the public key is not used: {why}"))?;
    let verdict =
        Verdict::pass(&args.org, &args.repo, args.pr, &args.head).map_err(|why| anyhow!(why))?;
    verdict
        .verify_line(&key, &args.line)
        .map_err(|why| anyhow!(why))
        .context("not a PASS signed by this key")
}
