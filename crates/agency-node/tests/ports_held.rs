//! No test binds a port number it does not hold: a number that was let go can be handed to a test that binds port 0
//! (agency#2962). A test node takes its port once, in `common/port.rs`, and keeps it however often it stops and starts;
//! every other bind in the tests is of port 0. This test reads the sources and names the line of a bind of a number.
use std::path::{Path, PathBuf};

/// Whether `text` binds a socket to a socket address whose port is not 0: `bind(("127.0.0.1", 0))` and
/// `bind("127.0.0.1:0")` let the system choose, any other port is a number.
fn binds_a_number(text: &str) -> bool {
    let code: String = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ");
    let Some(at) = code.find("bind(") else {
        return false;
    };
    let argument = code[at + "bind(".len()..].trim_start();
    let is_address = argument.starts_with('(') || argument.starts_with('"');
    let is_port_zero = argument.contains(":0\"") || argument.contains(", 0)");
    is_address && !is_port_zero
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn only_the_module_that_holds_ports_binds_a_number() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = vec![];
    sources(&tests, &mut files);
    assert!(files.len() > 50, "the tests are read");
    // The module that holds ports, this file (it names the binds it looks for), and the one that probes a held port.
    let allowed = ["port.rs", "ports_held.rs", "restart_keeps_port.rs"];
    let mut found = vec![];
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if allowed.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (number, line) in lines.iter().enumerate() {
            // A bind that opens a line and ends it (`bind(`) holds its address on the next.
            let window = lines[number..lines.len().min(number + 2)].join("\n");
            if line.contains("bind(") && binds_a_number(&window) {
                found.push(format!("{}:{}: {}", name, number + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "bind port 0, or take the port of a test node (common/port.rs):\n{}",
        found.join("\n")
    );
}

#[test]
fn a_bind_of_a_number_is_told_from_a_bind_of_port_zero() {
    for number in [
        r#"TcpListener::bind(("127.0.0.1", self.port)).await.unwrap()"#,
        r#"let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();"#,
        r#"std::net::TcpListener::bind("127.0.0.1:8080").unwrap()"#,
        r#"socket.bind(([127, 0, 0, 1], port).into()).unwrap();"#,
    ] {
        assert!(binds_a_number(number), "{number}");
    }
    for zero in [
        r#"tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap()"#,
        r#"tokio::net::TcpListener::bind(("127.0.0.1", 0))"#,
        r#"std::net::TcpListener::bind("127.0.0.1:0").unwrap();"#,
        r#"let _ = UnixListener::bind(&socket).unwrap(); // not a port"#,
        r#"// TcpListener::bind(("127.0.0.1", port))"#,
        "let listener = tokio::net::TcpListener::bind(",
    ] {
        assert!(!binds_a_number(zero), "{zero}");
    }
}
