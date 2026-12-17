//! A notification of the desktop session's notification server (the Desktop Notifications Specification, over the
//! session bus). The app's desktop entry is named in it, so that the server shows the app's name and icon.
use crate::{Unshown, markup_escaped};
use std::collections::HashMap;
use zbus::{blocking::Connection, zvariant::Value};

const DESKTOP_ENTRY: &str = "agency-desktop";
/// The server's own choice of how long a notification stays.
const SERVER_TIMEOUT: i32 = -1;

pub(crate) fn show(title: &str, body: &str) -> Result<(), Unshown> {
    let connection = Connection::session().map_err(|_| Unshown)?;
    let hints = HashMap::from([("desktop-entry", Value::from(DESKTOP_ENTRY))]);
    let actions: Vec<&str> = Vec::new();
    connection
        .call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &(
                title,
                0u32,
                DESKTOP_ENTRY,
                title,
                markup_escaped(body),
                actions,
                hints,
                SERVER_TIMEOUT,
            ),
        )
        .map(|_| ())
        .map_err(|_| Unshown)
}
