//! Reading every file of a folder, for an answer that must cover all of them: a folder or a file that cannot be read,
//! or a file that does not parse, is an error, never a shorter list (`files::read_all` skips them).
use agency_core::{Error, Result};
use serde::de::DeserializeOwned;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Every `.json` file in `dir`, in name order. A folder that does not exist holds nothing. The error names the file or
/// the folder by its own name and says what went wrong, never the path or what a file holds.
pub fn read_all_strict<T: DeserializeOwned>(dir: &Path) -> Result<Vec<T>> {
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
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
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
            serde_json::from_str(&text).map_err(|error| unreadable(&name, error.to_string()))
        })
        .collect()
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
            read_all_strict::<u32>(&root.path().join("orgs")).unwrap(),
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
        assert_eq!(read_all_strict::<u32>(root.path()).unwrap(), [1, 2]);
    }

    #[test]
    fn a_file_that_does_not_parse_is_an_error_naming_it_and_not_its_content_or_path() {
        let root = folder();
        fs::write(root.path().join("a.json"), "1").unwrap();
        fs::write(root.path().join("b.json"), "secret words").unwrap();
        let error = read_all_strict::<u32>(root.path()).unwrap_err().to_string();
        assert!(error.contains("b.json"), "{error}");
        assert!(!error.contains("secret words"), "{error}");
        assert!(!error.contains(root.path().to_str().unwrap()), "{error}");
    }

    #[test]
    fn a_folder_that_is_not_one_is_an_error() {
        let root = folder();
        let not_a_folder = root.path().join("orgs");
        fs::write(&not_a_folder, "").unwrap();
        let error = read_all_strict::<u32>(&not_a_folder)
            .unwrap_err()
            .to_string();
        assert!(error.contains("orgs"), "{error}");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error() {
        let root = folder();
        // A folder named like a file cannot be read as one, whoever runs the test.
        fs::create_dir(root.path().join("a.json")).unwrap();
        assert!(read_all_strict::<u32>(root.path()).is_err());
    }
}
