//! What the person has chosen in the app, kept between runs: today only whether a confirmation comes before a decision
//! is signed and sent. It is not a secret, so it is a small file in the app's configuration directory and not an entry
//! of the credential store.
use desktop_decide::Confirmation;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Where the choices are kept, and how they are read and changed.
pub trait Preferences: Send + Sync {
    /// The setting for the confirmation: asked unless the person chose otherwise, and asked again when what is kept
    /// cannot be read.
    fn confirmation(&self) -> Confirmation;
    fn set_confirmation(&self, confirmation: Confirmation) -> io::Result<()>;
}

/// Kept for this run only: a development run and the tests do not write to the person's directories.
pub struct InMemory(Mutex<Confirmation>);

impl Default for InMemory {
    fn default() -> Self {
        Self(Mutex::new(Confirmation::Ask))
    }
}

impl Preferences for InMemory {
    fn confirmation(&self) -> Confirmation {
        self.0.lock().map_or(Confirmation::Ask, |kept| *kept)
    }

    fn set_confirmation(&self, confirmation: Confirmation) -> io::Result<()> {
        *self.0.lock().map_err(|_| io::Error::other("poisoned"))? = confirmation;
        Ok(())
    }
}

/// Kept in a JSON file, `{"confirmBefore": false}` for "do not ask" as the web keeps its own setting: only that value
/// turns the confirmation off, and a file that is missing or unreadable asks.
pub struct File {
    path: PathBuf,
}

impl File {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The file of this machine's person, or none where the environment names no directory.
    pub fn of_this_machine() -> Option<Self> {
        path_in(|name| std::env::var_os(name), cfg!(windows)).map(Self::at)
    }

    fn read(path: &Path) -> Confirmation {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Confirmation::Ask;
        };
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(value) if value.get("confirmBefore") == Some(&serde_json::Value::Bool(false)) => {
                Confirmation::Skip
            }
            _ => Confirmation::Ask,
        }
    }
}

impl Preferences for File {
    fn confirmation(&self) -> Confirmation {
        Self::read(&self.path)
    }

    fn set_confirmation(&self, confirmation: Confirmation) -> io::Result<()> {
        let is_asked = confirmation == Confirmation::Ask;
        let body = serde_json::json!({ "confirmBefore": is_asked }).to_string();
        if let Some(directory) = self.path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        // Written beside the file and moved over it, so that a file is never half written.
        let beside = self.path.with_extension("json.part");
        std::fs::write(&beside, body)?;
        std::fs::rename(&beside, &self.path)
    }
}

const FILE_NAME: &str = "preferences.json";

/// The app's own directory for this machine's person, or none where the environment names none.
#[cfg_attr(
    not(all(windows, feature = "windows-device-key")),
    expect(
        dead_code,
        reason = "only the build with the Windows key store keeps a file of its own there yet (#2138)"
    )
)]
pub fn app_directory_of_this_machine() -> Option<PathBuf> {
    app_directory_in(|name| std::env::var_os(name), cfg!(windows))
}

/// The app's directory from the environment: `%APPDATA%\Agency` on Windows, else `$XDG_CONFIG_HOME/agency` or
/// `$HOME/.config/agency`. An empty value names nothing.
fn app_directory_in(var: impl Fn(&str) -> Option<OsString>, is_windows: bool) -> Option<PathBuf> {
    let named = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if is_windows {
        return Some(named("APPDATA")?.join("Agency"));
    }
    let base = named("XDG_CONFIG_HOME").or_else(|| named("HOME").map(|home| home.join(".config")));
    Some(base?.join("agency"))
}

/// The file's place: in the app's directory.
fn path_in(var: impl Fn(&str) -> Option<OsString>, is_windows: bool) -> Option<PathBuf> {
    app_directory_in(var, is_windows).map(|directory| directory.join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("agency-preferences-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        path
    }

    #[test]
    fn a_change_is_kept_in_the_file_and_read_back() {
        let place = directory("round").join("agency").join(FILE_NAME);
        let kept = File::at(place.clone());
        assert_eq!(kept.confirmation(), Confirmation::Ask, "nothing kept asks");
        kept.set_confirmation(Confirmation::Skip).unwrap();
        assert_eq!(File::at(place.clone()).confirmation(), Confirmation::Skip);
        assert_eq!(
            std::fs::read_to_string(&place).unwrap(),
            r#"{"confirmBefore":false}"#
        );
        kept.set_confirmation(Confirmation::Ask).unwrap();
        assert_eq!(File::at(place.clone()).confirmation(), Confirmation::Ask);
        assert!(!place.with_extension("json.part").exists());
        std::fs::remove_dir_all(place.parent().unwrap().parent().unwrap()).ok();
    }

    #[test]
    fn only_the_web_s_off_value_turns_the_confirmation_off() {
        let place = directory("values").join(FILE_NAME);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        for (text, expected) in [
            (r#"{"confirmBefore":false}"#, Confirmation::Skip),
            (r#"{"confirmBefore":true}"#, Confirmation::Ask),
            (r#"{"confirmBefore":"off"}"#, Confirmation::Ask),
            (r#"{"confirmBefore":null}"#, Confirmation::Ask),
            (r#"{}"#, Confirmation::Ask),
            ("not json", Confirmation::Ask),
            ("", Confirmation::Ask),
        ] {
            std::fs::write(&place, text).unwrap();
            assert_eq!(File::at(place.clone()).confirmation(), expected, "{text}");
        }
        std::fs::remove_dir_all(place.parent().unwrap()).ok();
    }

    #[test]
    fn a_directory_that_cannot_be_written_is_an_error_and_not_a_silent_choice() {
        let blocker = directory("blocked");
        std::fs::write(&blocker, "a file where a directory should be").unwrap();
        let kept = File::at(blocker.join("agency").join(FILE_NAME));
        assert!(kept.set_confirmation(Confirmation::Skip).is_err());
        assert_eq!(kept.confirmation(), Confirmation::Ask);
        std::fs::remove_file(&blocker).ok();
    }

    #[test]
    fn the_file_is_in_the_directory_of_the_platform() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            }
        };
        assert_eq!(
            path_in(env(&[("APPDATA", "C:/Users/a/AppData/Roaming")]), true),
            Some(PathBuf::from(
                "C:/Users/a/AppData/Roaming/Agency/preferences.json"
            ))
        );
        assert_eq!(
            path_in(env(&[("XDG_CONFIG_HOME", "/c"), ("HOME", "/h")]), false),
            Some(PathBuf::from("/c/agency/preferences.json"))
        );
        assert_eq!(
            path_in(env(&[("HOME", "/h")]), false),
            Some(PathBuf::from("/h/.config/agency/preferences.json"))
        );
        assert_eq!(
            path_in(env(&[("XDG_CONFIG_HOME", ""), ("HOME", "")]), false),
            None
        );
        assert_eq!(path_in(env(&[("HOME", "/h")]), true), None);
    }

    #[test]
    fn what_is_kept_in_memory_is_read_back() {
        let kept = InMemory::default();
        assert_eq!(kept.confirmation(), Confirmation::Ask);
        kept.set_confirmation(Confirmation::Skip).unwrap();
        assert_eq!(kept.confirmation(), Confirmation::Skip);
    }
}
