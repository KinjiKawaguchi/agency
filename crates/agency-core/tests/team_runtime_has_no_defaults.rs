//! The `TeamRuntime` port has no default bodies, so a decorator of a runtime (`TimedRuntime` in
//! `agency-adapters`) that does not forward an op does not compile: with a default, the node would run it in
//! place of the runtime it wraps, and the op would look unsupported (agency#3540). The defaults live in
//! `PartialRuntime`, which no decorator implements.

const PORT: &str = include_str!("../src/ports/runtime.rs");

/// The lines of the trait's body, its doc comments left out.
fn trait_body(source: &str) -> Vec<&str> {
    let mut lines = source.lines();
    lines
        .by_ref()
        .find(|line| line.starts_with("pub trait TeamRuntime"))
        .expect("the port declares TeamRuntime");
    lines
        .take_while(|line| *line != "}")
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

#[test]
fn no_method_of_the_team_runtime_port_has_a_body() {
    let body = trait_body(PORT);
    assert!(
        body.iter().any(|line| line.contains("fn view(")),
        "the trait's body was not found"
    );
    let with_body: Vec<&str> = body
        .iter()
        .copied()
        .filter(|line| line.contains('{'))
        .collect();
    assert!(
        with_body.is_empty(),
        "TeamRuntime declares a default body, which a decorator would run in place of its runtime; put it in \
         PartialRuntime: {with_body:?}"
    );
}

#[test]
fn a_default_body_is_found() {
    let with_default = "pub trait TeamRuntime: Send + Sync {\n    \
        /// An op.\n    \
        async fn view(&self) -> u8;\n    \
        async fn members(&self) -> u8 {\n        0\n    }\n}\n";
    let body = trait_body(with_default);
    assert!(body.iter().any(|line| line.contains('{')));
    assert!(!body.iter().any(|line| line.contains("///")));
}
