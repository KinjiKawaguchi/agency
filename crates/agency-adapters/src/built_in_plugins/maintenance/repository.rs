//! The repositories an entry of the maintenance plugin lists. A repository is the only thing a request's path is made
//! of, so it holds no character that could change where the request goes.
use super::host::API_ORIGIN;
use agency_proto::plugin::SettingValue;
use std::collections::BTreeMap;

/// The setting that names the repositories, as `owner/name` lines.
pub const REPOSITORIES: &str = "repos";
/// At most this many repositories.
pub const MAX_REPOSITORIES: usize = 30;
/// A repository's `owner/name` is at most this long: it is the name of an item of a measure (80 characters).
const MAX_FULL_NAME: usize = 80;

/// A repository by its owner and name, as GitHub names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    owner: String,
    name: String,
}

impl Repository {
    /// `owner/name`: an owner of 1 to 39 letters, digits and hyphens, and a name of 1 to 100 letters, digits, dots,
    /// hyphens and underscores that is not `.` or `..`, the two at most 80 characters with the slash.
    pub fn parse(raw: &str) -> Option<Self> {
        let (owner, name) = raw.split_once('/')?;
        let is_owner = (1..=39).contains(&owner.len())
            && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let is_name = (1..=100).contains(&name.len())
            && name != "."
            && name != ".."
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        let is_short = raw.len() <= MAX_FULL_NAME;
        (is_owner && is_name && is_short).then(|| Self {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// The repositories the settings name, or why they cannot be read (the words continue `settings`: `.repos[1] is not
/// owner/name`).
pub fn repositories(settings: &BTreeMap<String, SettingValue>) -> Result<Vec<Repository>, String> {
    let is_known = |name: &str| name == REPOSITORIES || name == API_ORIGIN;
    if let Some(unknown) = settings.keys().find(|name| !is_known(name)) {
        return Err(format!(".{unknown} is not a setting of this plugin"));
    }
    let lines = match settings.get(REPOSITORIES) {
        None => return Ok(vec![]),
        Some(SettingValue::Lines(lines)) => lines,
        Some(_) => return Err(format!(".{REPOSITORIES} is not lines")),
    };
    if lines.len() > MAX_REPOSITORIES {
        return Err(format!(
            ".{REPOSITORIES} names more than {MAX_REPOSITORIES} repositories"
        ));
    }
    let mut named: Vec<String> = Vec::new();
    let mut repositories = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let repository = Repository::parse(line)
            .ok_or_else(|| format!(".{REPOSITORIES}[{index}] is not owner/name"))?;
        // GitHub's owners and names are the same whatever their case: a repository named twice would be counted twice.
        let key = repository.full_name().to_ascii_lowercase();
        if named.contains(&key) {
            return Err(format!(
                ".{REPOSITORIES}[{index}] names a repository named before"
            ));
        }
        named.push(key);
        repositories.push(repository);
    }
    Ok(repositories)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_an_owner_and_a_name_and_nothing_that_changes_a_path() {
        for good in ["acme/app", "a-b/c.d_e", "acme/.github", "acme/a..b"] {
            assert!(Repository::parse(good).is_some(), "{good}");
        }
        for bad in [
            "",
            "acme",
            "acme/",
            "/app",
            "acme/app/x",
            "acme/..",
            "acme/.",
            "a_b/app",
            "acme/app?x=1",
            "acme/app#",
            "acme/a b",
            "acme/../x",
            "acme\\app",
            "acme/app%2f",
            "ac me/app",
            "acme/app\n",
        ] {
            assert!(Repository::parse(bad).is_none(), "{bad:?}");
        }
        let long = format!("{}/app", "a".repeat(40));
        assert!(Repository::parse(&long).is_none(), "an owner of 40");
        let long = format!("acme/{}", "a".repeat(101));
        assert!(Repository::parse(&long).is_none(), "a name of 101");
        let eighty = format!("{}/{}", "o".repeat(39), "r".repeat(40));
        let eighty_one = format!("{}/{}", "o".repeat(39), "r".repeat(41));
        assert!(Repository::parse(&eighty).is_some());
        assert!(
            Repository::parse(&eighty_one).is_none(),
            "81 characters is not an item's name"
        );
    }
}
