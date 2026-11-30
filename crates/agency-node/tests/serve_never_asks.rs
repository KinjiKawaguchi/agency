//! A node that serves has no one to ask for a root key's passphrase: `agency serve` says so before it does anything, so
//! that no path of a serving node prompts on the terminal it was started in. The rest of the code cannot tell, so the
//! source is read, as `definitions_are_kept_through_one_function` reads it for the definitions.
use std::fs;

#[test]
fn agency_serve_says_it_asks_no_one_before_anything_else() {
    let source =
        fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/serve_cli.rs")).unwrap();
    let start = source
        .find("pub async fn serve(")
        .expect("serve_cli.rs has `serve`");
    let body = &source[start..];
    let opening = body.find('{').unwrap();
    let first_lines: Vec<&str> = body[opening + 1..]
        .lines()
        .filter(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("//")
        })
        .take(2)
        .collect();
    assert!(
        first_lines
            .iter()
            .any(|line| line.contains("passphrase_prompt::never_ask()")),
        "serve must call passphrase_prompt::never_ask() first, before anything that could sign: {first_lines:?}"
    );
}
