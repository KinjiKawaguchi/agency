//! The Linux notifier against a notification server of a private session bus: what the server is sent, and a bus with
//! no server.
#![cfg(target_os = "linux")]
use desktop_notify::{Notifier, SystemNotifier, Unshown};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};
use zbus::{blocking::connection::Builder, interface, zvariant::OwnedValue};

/// What the stand-in server was sent: the app's name, the summary, the body and the desktop entry hint.
type Sent = Arc<Mutex<Vec<(String, String, String, Option<String>)>>>;

struct Server {
    sent: Sent,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let entry = hints
            .get("desktop-entry")
            .and_then(|value| String::try_from(value.clone()).ok());
        self.sent
            .lock()
            .unwrap()
            .push((app_name, summary, body, entry));
        1
    }
}

/// A session bus of the test's own, stopped when dropped.
struct Bus(Child);

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn private_bus() -> (Bus, String) {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon runs");
    let mut address = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    (Bus(child), address.trim().to_owned())
}

/// One test, since the notifier finds the bus by the process's environment.
#[test]
fn a_notification_is_sent_as_text_and_a_bus_without_a_server_leaves_it_unshown() {
    let (_bus, address) = private_bus();
    // SAFETY: this test binary has this one test, so no other thread reads the environment.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };

    assert_eq!(
        SystemNotifier.show("Agency", "AI agent “Lead” replied"),
        Err(Unshown)
    );

    let sent = Sent::default();
    let _server = Builder::address(address.as_str())
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .serve_at(
            "/org/freedesktop/Notifications",
            Server { sent: sent.clone() },
        )
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(
        SystemNotifier.show("Agency", "AI agent “<b>A&B</b>” replied"),
        Ok(())
    );
    assert_eq!(
        sent.lock().unwrap().as_slice(),
        [(
            "Agency".to_owned(),
            "Agency".to_owned(),
            "AI agent “&lt;b&gt;A&amp;B&lt;/b&gt;” replied".to_owned(),
            Some("agency-desktop".to_owned()),
        )]
    );
}
