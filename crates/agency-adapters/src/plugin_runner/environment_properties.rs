//! A property over generated environments ("Plugins" in docs/protocol.md, "How a command is run"; agency#1944): **a
//! command is given `PATH` and the keys its entry names, each the value of its variable, and nothing else; and a key
//! whose variable is unset or shorter than 8 characters means no command at all.** The real command's view of it is
//! `tests.rs` (`a_command_sees_path_and_its_keys_and_no_other_variable_or_descriptor`); this is every combination of
//! what the node's process holds and what an entry names.
//!
//! What is generated: the node's variables, from names that include `HOME`, the node's own (`AGENCY_*`) and the keys',
//! each unset or of 0 to 12 characters, some of two bytes (so that a length in bytes and one in characters differ);
//! and an entry naming 0 to 3 keys. What is assumed: `Command::env_clear` and `envs` (process.rs) give the command
//! exactly what `given` answers.
use super::*;
use agency_core::config::PluginKeyConfig;
use agency_proto::Id;
use proptest::prelude::*;
use proptest::sample::{select, subsequence};
use std::collections::BTreeMap;

const NAMES: [&str; 8] = [
    "PATH",
    "HOME",
    "AGENCY_TOKEN",
    "AGENCY_DIR",
    "DEPS_TOKEN",
    "GH_TOKEN",
    "SECOND_KEY",
    "LANG",
];
const KEY_NAMES: [&str; 3] = ["DEPS_TOKEN", "GH_TOKEN", "SECOND_KEY"];

fn variables() -> impl Strategy<Value = BTreeMap<&'static str, String>> {
    let value = proptest::collection::vec(select(vec!['a', '7', '-', 'é']), 0..=12)
        .prop_map(|chars| chars.into_iter().collect::<String>());
    proptest::collection::btree_map(select(NAMES.to_vec()), value, 0..=NAMES.len())
}

fn runner(variables: BTreeMap<&'static str, String>) -> (tempfile::TempDir, CommandPlugins) {
    let root = tempfile::tempdir().unwrap();
    let environment: Environment = Box::new(move |name| variables.get(name).cloned());
    let runner =
        CommandPlugins::new(root.path(), Box::new(|_: &str| {})).with_environment(environment);
    (root, runner)
}

fn entry(keys: &[&str]) -> PluginConfig {
    let argv = vec!["/bin/true".to_owned()];
    PluginConfig::command(Id::parse("deps").unwrap(), "Deps", "Dependencies", argv).with_keys(
        keys.iter()
            .map(|name| PluginKeyConfig::new(name.to_lowercase(), *name))
            .collect(),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn a_command_is_given_path_and_its_keys_and_nothing_else(
        variables in variables(),
        keys in subsequence(KEY_NAMES.to_vec(), 0..=3),
    ) {
        let (_root, runner) = runner(variables.clone());
        let given = runner.given(&entry(&keys));
        let is_missing = keys.iter().any(|name| {
            variables.get(name).is_none_or(|value| value.chars().count() < 8)
        });
        if is_missing {
            prop_assert!(matches!(given, Err(PluginFailure::KeyMissing)));
            return Ok(());
        }
        let Ok(given) = given else {
            return Err(TestCaseError::fail("every key is set and long enough, and nothing was given"));
        };
        let mut expected: Vec<(String, String)> = keys
            .iter()
            .map(|name| ((*name).to_owned(), variables[name].clone()))
            .collect();
        if let Some(path) = variables.get("PATH") {
            expected.push(("PATH".to_owned(), path.clone()));
        }
        let env: Vec<(String, String)> = given
            .env
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_owned()))
            .collect();
        prop_assert_eq!(env, expected);
        let key_values: Vec<String> = keys.iter().map(|name| variables[name].clone()).collect();
        prop_assert_eq!(given.keys, key_values);
    }
}
