//! A head of a unit or of the org holds no authority (agency#674): no code that decides who may sign, write, read,
//! join, claim, add a device, decide, or be addressed reads a head. This test reads every source of the crates and
//! fails when a file not listed below names `head`, so that a new reader of a head is added here on purpose, with
//! why, and is read for it.
use std::path::Path;

/// The sources that may name `head`, and why none of them decides authority.
const MAY_NAME_A_HEAD: [(&str, &str); 48] = [
    (
        "crates/agency-node/src/mcp/org_changes.rs",
        "change_org's schema names a unit's head as a field of the change, and refuses a change of the org's head before signing; who may sign comes from the root's delegation, which the root's node checks, never from who heads a unit",
    ),
    (
        "crates/agency-node/src/mcp/org_changes/tests.rs",
        "change_org's tests: a change that sets the org's head never reaches the holder",
    ),
    (
        "crates/agency-proto/src/verdict.rs",
        "the head of a pull request, a commit; no unit's or the org's head, and it decides no one's authority",
    ),
    (
        "crates/agency-proto/src/verdict/tests.rs",
        "the head of a pull request, a commit, in the verdict's tests",
    ),
    (
        "crates/agency-proto/src/proofs/verdict.rs",
        "the head of a pull request, a commit, in the verdict's proof",
    ),
    (
        "crates/agency-node/src/agent_verdict_cli.rs",
        "the head of a pull request, a commit, as the argument of sign-verdict and verify-verdict",
    ),
    (
        "crates/agency-proto/src/org/definition.rs",
        "the definition's fields",
    ),
    (
        "crates/agency-proto/src/org/people.rs",
        "a department's head, as a field of the department",
    ),
    (
        "crates/agency-proto/src/org/validate.rs",
        "the shape-1 checks of a department's head",
    ),
    (
        "crates/agency-proto/src/org_model.rs",
        "the model: who heads a unit and whom one reports to",
    ),
    (
        "crates/agency-proto/src/org_model/tests.rs",
        "the model's tests",
    ),
    (
        "crates/agency-proto/src/unit_keys.rs",
        "a unit's key may set heads below its unit only from within its subtree; the key comes from the root's delegation, never from who heads the unit",
    ),
    (
        "crates/agency-proto/src/agent_unit_keys/change.rs",
        "an agent's key may head a unit only by a member of its subtree, and never changes where the owner is named a head; the key comes from the root's delegation, never from who heads the unit",
    ),
    (
        "crates/agency-proto/src/root_approval/browser_rows.rs",
        "a browser's approval may change who heads a unit, as a field of the unit; who may approve comes from the device's key custody, never from who heads the unit",
    ),
    (
        "crates/agency-proto/src/root_approval/browser_tests.rs",
        "the tests of what a browser approves: a head changed, on a unit and on the org",
    ),
    (
        "crates/agency-proto/src/root_approval/browser_properties.rs",
        "the property tests of what a browser approves: a generated change of a unit's head",
    ),
    (
        "crates/agency-proto/src/org_units.rs",
        "the shape-2 types and their checks",
    ),
    (
        "crates/agency-proto/src/org_units/tests.rs",
        "the shape-2 tests",
    ),
    (
        "crates/agency-proto/src/org_chart.rs",
        "the chart a screen draws: who heads a unit, and whom one reports to",
    ),
    (
        "crates/agency-proto/src/org_chart/tests.rs",
        "the chart's tests",
    ),
    (
        "crates/agency-proto/src/about.rs",
        "the field guard names the path departments[].head",
    ),
    (
        "crates/agency-proto/src/seat.rs",
        "a test builds a department with no head",
    ),
    (
        "crates/agency-proto/src/directory.rs",
        "the directory a client shows: a department's head, for people to read",
    ),
    (
        "crates/agency-core/src/change_plan.rs",
        "says the org's head of a list of changes in words, for the owner to read",
    ),
    (
        "crates/agency-core/src/reorganize.rs",
        "applies a list of changes that write heads, and plans the heads of a move from what a runtime reports: it checks a head is a person or an agent and decides nothing",
    ),
    (
        "crates/agency-core/src/units.rs",
        "the commands of units, agents and the org head: they write a head and check it is a person or an agent",
    ),
    (
        "crates/agency-node/src/unit_cli.rs",
        "prints the head of a unit and the lead a runtime names, for the owner to compare",
    ),
    (
        "crates/agency-core/src/org_chart.rs",
        "builds the chart a screen draws: who heads a unit, and whom one reports to",
    ),
    (
        "crates/agency-core/src/directory.rs",
        "builds that directory",
    ),
    (
        "crates/agency-core/src/departments.rs",
        "the command that sets a department's head",
    ),
    (
        "crates/agency-core/src/change_words/teams.rs",
        "the history's words: a version that names another head",
    ),
    (
        "crates/agency-proto/src/history.rs",
        "the history's fields: who heads a unit or the org after a change, by id and name, for a person to read",
    ),
    (
        "crates/agency-core/src/change_words/says.rs",
        "finds the name of a new head for the history's fields; it compares two versions and decides nothing",
    ),
    (
        "crates/agency-core/src/change_words/sentences_tests.rs",
        "tests that the sentence of a new head is written from its fields",
    ),
    (
        "crates/agency-core/src/change_words/values_tests.rs",
        "tests that a new head is named by id and name in the history's fields",
    ),
    (
        "crates/agency-core/src/change_words/unnamed.rs",
        "lists a head among the fields that have words, so that a change of one is said as what it is; it compares two versions and decides nothing",
    ),
    (
        "crates/agency-core/src/change_words/tests.rs",
        "tests of the words for a version that names another head",
    ),
    (
        "crates/agency-core/src/change_words/complete_tests.rs",
        "tests that a change of a head is said",
    ),
    (
        "crates/agency-core/src/change_words/added_tests.rs",
        "tests that who heads a unit that is added is said",
    ),
    (
        "crates/agency-core/src/change_words/turned_tests.rs",
        "tests that another head of a unit that becomes a team, or stops being one, is said",
    ),
    (
        "crates/agency-core/src/change_words/places_tests.rs",
        "tests that a department changing both parent and head has a line in the history for each",
    ),
    (
        "crates/agency-core/src/change_words/weight_tests.rs",
        "tests that a new head is named in the prompt beside many other changes",
    ),
    (
        "crates/agency-core/src/change_words/property_tests.rs",
        "tests that a change of a head keeps its words beside other changes",
    ),
    (
        "crates/agency-core/src/members.rs",
        "says a member heads a department when it is removed",
    ),
    (
        "crates/agency-node/src/dept_cli.rs",
        "prints a department's head",
    ),
    (
        "crates/agency-core/src/delivery/kinds.rs",
        "another meaning: the head of a pull request's title",
    ),
    (
        "crates/agency-node/src/logs_cli.rs",
        "another meaning: `| head` in a comment",
    ),
    (
        "crates/agency-node/src/metrics_cli.rs",
        "another meaning: `| head` in a comment",
    ),
];

/// Whether `source` names a head: the word `head`, not as part of another word such as `header` or `ahead`.
fn names_a_head(source: &str) -> bool {
    let bytes = source.as_bytes();
    source.match_indices("head").any(|(at, _)| {
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(at + 4).copied();
        let is_word_char = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
    })
}

fn sources(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn only_the_listed_sources_name_a_head() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec![];
    for krate in [
        "agency-proto",
        "agency-core",
        "agency-adapters",
        "agency-node",
    ] {
        sources(&root.join("crates").join(krate).join("src"), &mut found);
    }
    assert!(found.len() > 100, "the sources are read");
    for path in found {
        let relative = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let is_listed = MAY_NAME_A_HEAD.iter().any(|(file, _)| *file == relative);
        if !is_listed {
            let source = std::fs::read_to_string(&path).unwrap();
            assert!(
                !names_a_head(&source),
                "{relative} names a head. A head holds no authority (#674): if this file must read one, list it in MAY_NAME_A_HEAD with why"
            );
        }
    }
    for (file, _) in MAY_NAME_A_HEAD {
        assert!(
            root.join(file).exists(),
            "{file} is listed and gone: take it out of the list"
        );
    }
}

#[test]
fn the_word_is_found_as_a_word_and_not_inside_another() {
    assert!(names_a_head("unit.head"));
    assert!(names_a_head("org.head()"));
    assert!(names_a_head("head: Some(id)"));
    assert!(!names_a_head("header_text(headers)"));
    assert!(!names_a_head("ahead of time; overhead"));
    assert!(!names_a_head("forehead"));
}
