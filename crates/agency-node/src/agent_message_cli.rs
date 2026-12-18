//! `agency agent-key send-message` (agency#4360): one agent message written with an agent key's file, for a harness that
//! has no model to ask for it. It makes the call the MCP tool `message_agent` makes (`agency_node::mcp::send_message`), so
//! the two cannot differ. The key is read as `agency mcp --key` reads it and is never printed, logged or put in an error.
use agency_adapters::files::DataDir;
use agency_node::mcp::{checked_text, send_message, Agent, Outcome};
use agency_proto::Id;
use anyhow::{anyhow, bail, Context, Result};
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct SendMessageArgs {
    #[arg(long)]
    org: String,
    /// The sender's team
    #[arg(long)]
    team: String,
    /// The sender: the agent's name in its team
    #[arg(long = "as", value_name = "NAME")]
    name: String,
    /// The agent key to sign with (the file `agency agent-key new` wrote)
    #[arg(long, value_name = "FILE")]
    key: PathBuf,
    /// The node that runs the sender's team, by the URL it is configured with, when it is not the node of this data directory
    #[arg(long, value_name = "URL")]
    node: Option<String>,
    /// The addressee's team, an id of the org
    #[arg(long = "to-team")]
    to_team: String,
    /// The addressee, as its team knows it
    #[arg(long)]
    to: String,
    /// The id of the agent message this one answers
    #[arg(long = "in-reply-to", value_name = "ID")]
    in_reply_to: Option<String>,
    /// The text, up to 4000 characters
    #[arg(
        long,
        conflicts_with = "text_file",
        required_unless_present = "text_file"
    )]
    text: Option<String>,
    /// A file that holds the text, so that a caller never puts it through a shell
    #[arg(long = "text-file", value_name = "FILE")]
    text_file: Option<PathBuf>,
}

/// The text to send, from the argument or the file, checked before anything is sent (`checked_text`).
pub fn text_of(args: &SendMessageArgs) -> Result<String> {
    let raw = match (&args.text, &args.text_file) {
        (Some(text), None) => text.clone(),
        (None, Some(file)) => std::fs::read_to_string(file)
            .with_context(|| format!("cannot read the text file {}", file.display()))?,
        _ => bail!("give the text with --text or --text-file, one of them"),
    };
    checked_text(&raw).map_err(|why| anyhow!(why))
}

/// `agency agent-key send-message`: prints the tool's sentence and exits 0 when the node took or queued the message, says the reason and exits 1 when it was
/// refused or could not be sent, exits 2 when the node was not reached (the request never left, so the caller can try again later), and exits 3 when the node
/// took the call and gave no answer (the message may be there: the caller reads `my_messages` before it sends again).
pub async fn run(data: &DataDir, args: &SendMessageArgs) -> Result<()> {
    let text = text_of(args)?;
    let agent = Agent {
        org: Id::parse(&args.org).map_err(anyhow::Error::msg)?,
        team: Id::parse(&args.team).map_err(anyhow::Error::msg)?,
        name: args.name.clone(),
    };
    Id::parse(&args.to_team).map_err(anyhow::Error::msg)?;
    let node = crate::mcp_cli::keyed_node(data, &args.key, args.node.as_deref())?;
    match send_message(
        agent,
        node,
        &args.to_team,
        &args.to,
        args.in_reply_to.as_deref(),
        &text,
    )
    .await
    {
        Outcome::Said(said) => {
            println!("{said}");
            Ok(())
        }
        Outcome::Refused(said) => {
            eprintln!("{said}");
            std::process::exit(1)
        }
        Outcome::Unreached(why) => {
            eprintln!("{why}");
            std::process::exit(2)
        }
        Outcome::Unsure(why) => {
            eprintln!(
                "{why}\nthe node may have taken the message: read my_messages before sending it again"
            );
            std::process::exit(3)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{text_of, SendMessageArgs};
    use clap::Parser;

    #[derive(Parser)]
    struct Command {
        #[command(flatten)]
        args: SendMessageArgs,
    }

    fn args(extra: &[&str]) -> SendMessageArgs {
        let mut words = vec![
            "agency",
            "--org",
            "acme",
            "--team",
            "web",
            "--as",
            "reviewer",
            "--key",
            "/k",
            "--to-team",
            "app",
            "--to",
            "author",
        ];
        words.extend(extra);
        Command::try_parse_from(words).unwrap().args
    }

    #[test]
    fn the_text_comes_from_the_argument_or_a_file_and_one_of_them() {
        assert_eq!(text_of(&args(&["--text", "Ready."])).unwrap(), "Ready.");
        let dir = std::env::temp_dir().join(format!("agency-send-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("text");
        std::fs::write(&file, "From a file.\n").unwrap();
        let from_file = args(&["--text-file", file.to_str().unwrap()]);
        assert_eq!(text_of(&from_file).unwrap(), "From a file.");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(Command::try_parse_from([
            "agency",
            "--org",
            "a",
            "--team",
            "b",
            "--as",
            "c",
            "--key",
            "/k",
            "--to-team",
            "d",
            "--to",
            "e"
        ])
        .is_err());
        assert!(Command::try_parse_from([
            "agency",
            "--org",
            "a",
            "--team",
            "b",
            "--as",
            "c",
            "--key",
            "/k",
            "--to-team",
            "d",
            "--to",
            "e",
            "--text",
            "x",
            "--text-file",
            "/t"
        ])
        .is_err());
    }

    #[test]
    fn a_text_that_is_empty_too_long_or_looks_secret_is_not_sent_and_is_not_repeated() {
        assert!(text_of(&args(&["--text", ""])).is_err());
        assert!(text_of(&args(&["--text", &"word ".repeat(801)])).is_err());
        assert!(text_of(&args(&["--text", &"word ".repeat(799)])).is_ok());
        let secret = "Push with ghp_0123456789abcdefghijABCDEFGHIJ012345 for now.";
        let said = text_of(&args(&["--text", secret])).unwrap_err().to_string();
        assert!(said.contains("holds a secret"), "{said}");
        assert!(!said.contains("ghp_"), "{said}");
    }
}
