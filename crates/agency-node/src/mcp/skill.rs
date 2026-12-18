//! The `request-page` skill (agency#4589), which `agency mcp` offers through the MCP skills extension
//! (`io.modelcontextprotocol/skills`) to a client that says it takes it: what a page can do and its rules, from the
//! same docs/request-page-guide.md that `page_guide` gives, how to start from `page_template` and what to do with a
//! refused page, and two whole example pages that keep every rule.
use super::request_page::GUIDE;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

/// The skill's name, which is also the last segment of its path.
pub(super) const NAME: &str = "request-page";

/// What a host shows of the skill and matches a task against.
const DESCRIPTION: &str = "Write the page that is the main body of a request to a person of your team (explanation.page of ask_owner). Use it before you file any proposal, or any request with options, figures or a design to show: what a page can do, the rules it keeps, and two whole pages to copy.";

/// The skill's own instructions, before the guide.
const HOW: &str = "# Request pages

A request's body is a page by default. When you propose something to a person of your team, or ask about options, figures or a design:

1. Call `page_template` with the request's title, its options and the key of the option you propose. Edit the page it gives: replace each placeholder in square brackets, put your figures in its table, and keep its token block, its places and its recommend message.
2. Read the example closer to your case, and copy what it does:
   - [examples/compare-options.html](examples/compare-options.html): options side by side in tabs, a slider for an assumption that redraws a chart drawn from a table in the page, and the recommend message. Its request's options are `keep`, `dedicated` and `split`.
   - [examples/screen-mock.html](examples/screen-mock.html): a working mock of a screen for each option, whose buttons move it between its states, beside the figures of a test. Its request's options are `one-step` and `two-steps`.
3. File it with `ask_owner`: `kind` `proposal`, `options` with the same keys, and an `explanation` with its `summary`, `background`, `parts` (which may be empty) and `page`, `{ \"html\": <the page>, \"fallback\": <its words> }`. When `ask_owner` refuses the page, its answer names each problem with its line and its place, and how to fix it: fix every one and call `ask_owner` again.

The rest of this skill is the guide that the tool `page_guide` also gives.

";

/// One file of the skill.
pub(super) struct File {
    pub path: &'static str,
    pub mime: &'static str,
    pub text: String,
}

impl File {
    fn uri(&self) -> String {
        format!("skill://{NAME}/{}", self.path)
    }
}

/// The skill's files, `SKILL.md` first.
pub(super) fn files() -> &'static [File] {
    static FILES: OnceLock<Vec<File>> = OnceLock::new();
    FILES.get_or_init(|| {
        vec![
            File {
                path: "SKILL.md",
                mime: "text/markdown",
                text: format!(
                    "---\nname: {NAME}\ndescription: \"{DESCRIPTION}\"\n---\n\n{HOW}{GUIDE}"
                ),
            },
            File {
                path: "examples/compare-options.html",
                mime: "text/html",
                text: include_str!("../../../../docs/request-page-examples/compare-options.html")
                    .to_owned(),
            },
            File {
                path: "examples/screen-mock.html",
                mime: "text/html",
                text: include_str!("../../../../docs/request-page-examples/screen-mock.html")
                    .to_owned(),
            },
        ]
    })
}

/// The URI of the skill's `SKILL.md`, which names the skill.
pub(super) fn uri() -> String {
    format!("skill://{NAME}/SKILL.md")
}

/// The skill's entry, as `skills/list` and `skills/get` give it: its frontmatter and every file with its digest.
pub(super) fn entry() -> Value {
    let resources: Vec<Value> = files()
        .iter()
        .map(|file| {
            let digest: String = Sha256::digest(file.text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
            json!({ "uri": file.uri(), "digest": format!("sha256:{digest}"), "size": file.text.len() })
        })
        .collect();
    json!({
        "uri": uri(),
        "frontmatter": { "name": NAME, "description": DESCRIPTION },
        "resources": resources
    })
}

/// The skill's files as resources, as `resources/list` gives them.
pub(super) fn resources() -> Vec<Value> {
    files()
        .iter()
        .map(|file| json!({ "uri": file.uri(), "name": format!("{NAME}/{}", file.path), "mimeType": file.mime }))
        .collect()
}

/// The contents of the file at `uri`, as `resources/read` gives them, or none for a URI the skill does not have.
pub(super) fn read(uri: &str) -> Option<Value> {
    let file = files().iter().find(|file| file.uri() == uri)?;
    Some(json!([{ "uri": uri, "mimeType": file.mime, "text": file.text }]))
}
