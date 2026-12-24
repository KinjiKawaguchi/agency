//! Where the app keeps its files: one place for the app and for the qualification run, which leaves its record there.
use std::ffi::OsString;
use std::path::PathBuf;

/// The app's own directory for this machine's person, or none where the environment names none.
pub fn app_directory_of_this_machine() -> Option<PathBuf> {
    app_directory_in(|name| std::env::var_os(name), cfg!(windows))
}

/// The app's directory from the environment: `%APPDATA%\Agency` on Windows, else `$XDG_CONFIG_HOME/agency` or
/// `$HOME/.config/agency`. An empty value names nothing.
pub fn app_directory_in(
    var: impl Fn(&str) -> Option<OsString>,
    is_windows: bool,
) -> Option<PathBuf> {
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
