//! The system's notifications, for the app to tell the person of something while they may be elsewhere. A notification
//! is a title and a body of plain text: nothing in it is read as markup, on either system.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

/// The identity the app has on Windows, which its Start menu entry also has (`release/windows/agency-desktop.iss`): a
/// toast is shown only for an app that a shortcut names so.
pub const APP_ID: &str = "Agency.Desktop";

/// The system did not show a notification: there is no notification server, or it refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unshown;

/// What shows a notification. The call may block: make it off the UI thread.
pub trait Notifier: Send + Sync {
    fn show(&self, title: &str, body: &str) -> Result<(), Unshown>;
}

/// The system's notifications. On a system this crate does not know, every notification is unshown.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemNotifier;

impl Notifier for SystemNotifier {
    fn show(&self, title: &str, body: &str) -> Result<(), Unshown> {
        #[cfg(target_os = "linux")]
        return linux::show(title, body);
        #[cfg(windows)]
        return windows::show(title, body);
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _ = (title, body);
            Err(Unshown)
        }
    }
}

/// Gives this process the app's identity, so that its toasts are the Start menu entry's. Call it once, before the
/// first window. Nothing on any other system.
pub fn claim_app_id() {
    #[cfg(windows)]
    windows::claim_app_id();
}

/// The body as a notification server that reads markup takes it as text: the specification lets a server read a small
/// part of HTML in the body, so `&`, `<` and `>` are written as entities, and a label from a node can never be markup.
pub fn markup_escaped(body: &str) -> String {
    body.chars()
        .fold(String::with_capacity(body.len()), |mut text, character| {
            match character {
                '&' => text.push_str("&amp;"),
                '<' => text.push_str("&lt;"),
                '>' => text.push_str("&gt;"),
                other => text.push(other),
            }
            text
        })
}

#[cfg(test)]
mod tests {
    use super::markup_escaped;

    #[test]
    fn a_body_with_markup_is_text() {
        assert_eq!(
            markup_escaped("AI agent “<b>A&B</b>” replied"),
            "AI agent “&lt;b&gt;A&amp;B&lt;/b&gt;” replied"
        );
        assert_eq!(
            markup_escaped("エージェント「Lead」が返信しました"),
            "エージェント「Lead」が返信しました"
        );
    }
}

#[cfg(test)]
mod app_id {
    #[test]
    fn the_start_menu_entry_has_the_apps_identity() {
        let script = include_str!("../../../release/windows/agency-desktop.iss");
        let entry = script
            .lines()
            .find(|line| line.starts_with("Name: \"{autoprograms}\\Agency\""))
            .expect("the Start menu entry");
        assert_eq!(
            entry
                .split("; ")
                .find(|part| part.starts_with("AppUserModelID: ")),
            Some(format!("AppUserModelID: \"{}\"", super::APP_ID).as_str())
        );
    }
}
