//! Reading every file of a folder, for an answer that must cover all of them: a folder or a file that cannot be read,
//! or a file that does not parse, is an error, never a shorter list (`files::read_all` skips them).
use agency_core::{Error, Result};
use serde::de::DeserializeOwned;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Every `.json` file in `dir` whose name without the extension `is_wanted`, in name order: a folder holds files of
/// other kinds beside the ones read, and those are not read at all, while a wanted file that cannot be read is an error. A
/// folder that does not exist holds nothing. The error names the file or the folder by its own name and says what went
/// wrong, never the path or what a file holds. Each comes with its name without the extension.
pub fn read_named_strict<T: DeserializeOwned>(
    dir: &Path,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<(String, T)>> {
    let folder = dir
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let unreadable = |name: &str, why: String| {
        Error::internal(format!(
            "the {folder} of this node could not be read: {name}: {why}"
        ))
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(unreadable(&folder, error.to_string())),
    };
    let mut paths = vec![];
    for entry in entries {
        let path = entry
            .map_err(|error| unreadable(&folder, error.to_string()))?
            .path();
        let is_json = path
            .extension()
            .is_some_and(|extension| extension == "json");
        let is_named = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(&is_wanted);
        if is_json && is_named {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let text =
                fs::read_to_string(path).map_err(|error| unreadable(&name, error.to_string()))?;
            let value = serde_json::from_str(&text)
                .map_err(|error| unreadable(&name, error.to_string()))?;
            let stem = path
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
            Ok((stem, value))
        })
        .collect()
}

/// `read_named_strict` without the names.
pub fn read_all_strict<T: DeserializeOwned>(
    dir: &Path,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<T>> {
    Ok(read_named_strict(dir, is_wanted)?
        .into_iter()
        .map(|(_, value)| value)
        .collect())
}

/// The one `.json` file at `path`: none when it is not there, and an error when it is there and cannot be read or does
/// not parse, so that a file that cannot be read is never taken for one that is not there. The error names the file by its
/// own name, never the path or what it holds.
pub fn read_one_strict<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let unreadable =
        |why: String| Error::internal(format!("{name} of this node could not be read: {why}"));
    match fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unreadable(error.to_string())),
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| unreadable(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn a_folder_that_does_not_exist_holds_nothing() {
        let root = folder();
        assert_eq!(
            read_all_strict::<u32>(&root.path().join("orgs"), |_| true).unwrap(),
            Vec::<u32>::new()
        );
    }

    #[test]
    fn the_files_come_in_name_order_and_only_the_json_ones() {
        let root = folder();
        fs::write(root.path().join("b.json"), "2").unwrap();
        fs::write(root.path().join("a.json"), "1").unwrap();
        fs::write(root.path().join("c.tmp-1-2"), "not json at all").unwrap();
        fs::create_dir(root.path().join("a.history")).unwrap();
        assert_eq!(
            read_all_strict::<u32>(root.path(), |_| true).unwrap(),
            [1, 2]
        );
    }

    #[test]
    fn a_file_the_name_does_not_want_is_not_read_and_a_wanted_one_that_does_not_parse_is_an_error()
    {
        let root = folder();
        fs::write(root.path().join("a.json"), "1").unwrap();
        fs::write(root.path().join("a.marks.json"), "{ not a number").unwrap();
        let is_name = |stem: &str| !stem.contains('.');
        assert_eq!(read_all_strict::<u32>(root.path(), is_name).unwrap(), [1]);
        fs::write(root.path().join("b.json"), "{ not a number").unwrap();
        assert!(read_all_strict::<u32>(root.path(), is_name).is_err());
    }

    #[test]
    fn a_file_read_on_its_own_is_none_when_it_is_not_there_and_an_error_when_it_cannot_be_read() {
        let root = folder();
        let path = root.path().join("a.json");
        assert_eq!(read_one_strict::<u32>(&path).unwrap(), None);
        fs::write(&path, "7").unwrap();
        assert_eq!(read_one_strict::<u32>(&path).unwrap(), Some(7));
        fs::write(&path, "{ not a number").unwrap();
        let error = read_one_strict::<u32>(&path).unwrap_err().message;
        assert!(
            error.contains("a.json") && error.contains("could not be read"),
            "{error}"
        );
        assert!(
            !error.contains("not a number") && !error.contains(root.path().to_str().unwrap()),
            "{error}"
        );
        let not_a_file = root.path().join("dir.json");
        fs::create_dir(&not_a_file).unwrap();
        assert!(read_one_strict::<u32>(&not_a_file).is_err());
    }

    #[test]
    fn the_names_come_with_the_files() {
        let root = folder();
        fs::write(root.path().join("b.json"), "2").unwrap();
        fs::write(root.path().join("a.json"), "1").unwrap();
        assert_eq!(
            read_named_strict::<u32>(root.path(), |_| true).unwrap(),
            [("a".to_owned(), 1), ("b".to_owned(), 2)]
        );
    }

    #[test]
    fn a_file_that_does_not_parse_is_an_error_naming_it_and_not_its_content_or_path() {
        let root = folder();
        fs::write(root.path().join("a.json"), "1").unwrap();
        fs::write(root.path().join("b.json"), "secret words").unwrap();
        let error = read_all_strict::<u32>(root.path(), |_| true)
            .unwrap_err()
            .to_string();
        assert!(error.contains("b.json"), "{error}");
        assert!(!error.contains("secret words"), "{error}");
        assert!(!error.contains(root.path().to_str().unwrap()), "{error}");
    }

    #[test]
    fn a_folder_that_is_not_one_is_an_error() {
        let root = folder();
        let not_a_folder = root.path().join("orgs");
        fs::write(&not_a_folder, "").unwrap();
        let error = read_all_strict::<u32>(&not_a_folder, |_| true)
            .unwrap_err()
            .to_string();
        assert!(error.contains("orgs"), "{error}");
    }

    #[test]
    fn one_file_is_none_when_missing_and_an_error_when_it_is_there_and_cannot_be_read() {
        let root = folder();
        let path = root.path().join("log.json");
        assert_eq!(read_one_strict::<u32>(&path).unwrap(), None);
        fs::write(&path, "7").unwrap();
        assert_eq!(read_one_strict::<u32>(&path).unwrap(), Some(7));
        fs::write(&path, "secret words { not json").unwrap();
        let error = read_one_strict::<u32>(&path).unwrap_err().to_string();
        assert!(error.contains("log.json"), "{error}");
        assert!(!error.contains("secret words"), "{error}");
        assert!(!error.contains(root.path().to_str().unwrap()), "{error}");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error() {
        let root = folder();
        // A folder named like a file cannot be read as one, whoever runs the test.
        fs::create_dir(root.path().join("a.json")).unwrap();
        assert!(read_all_strict::<u32>(root.path(), |_| true).is_err());
    }
}
