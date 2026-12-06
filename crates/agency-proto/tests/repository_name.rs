//! The one rule for a GitHub repository name, `owner/name`, wherever the node reads one: from its configuration, from a
//! report another node sends, and before it goes into a request path or a link.
use agency_proto::evaluation::{is_repository, MAX_REPOSITORY_BYTES};

#[test]
fn a_repository_is_two_parts_of_name_characters_and_neither_part_is_a_path_step() {
    for name in [
        "acme/app",
        "Acme/App",
        "a/b",
        "acme-labs/app.v2",
        "acme/_app-",
        "acme/.github",
        "acme/app..",
        "acme/a..b",
        "acme/.a",
        "acme/app.git",
        "acme/...",
    ] {
        assert!(is_repository(name), "{name}");
    }
    for name in [
        "",
        "acme",
        "acme/",
        "/app",
        "/",
        "acme/app/extra",
        "acme//app",
        "acme/ap p",
        "acme/app\n",
        "acme/app#1",
        "acme/app?x=1",
        "acme/app%2e",
        "acme\\app",
        "acmé/app",
        "acme/приложение",
        "..",
        "../app",
        "acme/..",
        "./app",
        "acme/.",
        "../..",
        "./.",
    ] {
        assert!(!is_repository(name), "{name:?}");
    }
}

#[test]
fn a_repository_is_at_most_what_github_allows_an_owner_and_a_name() {
    // An owner has at most 39 characters and a repository name 100, and the slash is one: 140 bytes.
    assert_eq!(MAX_REPOSITORY_BYTES, 140);
    let fits = format!("{}/{}", "o".repeat(39), "n".repeat(100));
    assert_eq!(fits.len(), MAX_REPOSITORY_BYTES);
    assert!(is_repository(&fits));
    assert!(!is_repository(&format!("{fits}x")));
}
