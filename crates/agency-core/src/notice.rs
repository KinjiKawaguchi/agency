//! What a push notification is about, and what it may say (docs/protocol.md, "Push notifications").
//! A title or label is `None` when the node leaves it out (`push.hideTitles`) or when there is none;
//! the adapter then sends the wording that names no title.
use agency_proto::client::PushEvent;
use agency_proto::org::printable;
use agency_proto::Id;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// A request that waits for the owner.
    Request {
        org: Id,
        team: Id,
        request: String,
        team_label: Option<String>,
        title: Option<String>,
    },
    /// A device that asks to be added: its id (`d-` and its pairing code) and the label it gave.
    Device { device: Id, label: Option<String> },
    /// A decision of the owner's that the team's node refused: the decision's id, and the request's title
    /// the decision log kept.
    Decision {
        org: Id,
        team: Id,
        id: String,
        title: Option<String>,
    },
    /// A recovery of an org whose root is the owner's account was started, and when it takes effect on
    /// this node. It names the org by id, never by label, so `hideTitles` keeps it whole.
    Recovery {
        org: Id,
        /// When this node took the start, and when the recovery takes effect on it (ISO 8601); both absent
        /// when it keeps no record of the start.
        started_at: Option<String>,
        takes_effect_at: Option<String>,
    },
    /// A change someone asked the root to sign waits for the owner: an id derived from its handle (never the
    /// handle), and what it changes (absent
    /// when the node hides titles, since it names a member's or a device's label).
    RootChange {
        org: Id,
        id: String,
        what: Option<String>,
        /// How many changes wait in the org when it is told.
        waiting: u32,
    },
    /// An agent replied to the owner: the conversation (the team and the agent's `talkWith`), the reply's id, and
    /// the agent's label (absent when the node hides titles or has none). Never the reply's text.
    Reply {
        org: Id,
        team: Id,
        talk_with: String,
        id: String,
        label: Option<String>,
    },
    /// A team's node has not answered for 24 hours (`is_back` false), or answers again after that was told (`is_back`
    /// true). It names the org and the first of the teams that wait on the node by id, the team's label (absent when
    /// the node hides titles or knows none), and how many teams wait on the node in all. Never what the node said.
    TeamNode {
        org: Id,
        team: Id,
        label: Option<String>,
        teams: u32,
        is_back: bool,
    },
}

/// One notification, and the badge: how many requests are the owner's to decide across all their teams
/// when it is sent (a request's own notification included).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub badge: u32,
}

impl Notice {
    /// The notice with every text someone else wrote (a team's label, a request's title, a device's label, the
    /// words of a change) made printable: each character that could hide or reorder how it reads, a line break
    /// included, is `?` (`agency_proto::org::printable`). A notice reaches a lock screen, where such a character
    /// could make a line say something it does not. Every adapter builds its message from this.
    pub fn printable(&self) -> Notice {
        let shown = |text: &Option<String>| text.as_deref().map(printable);
        let kind = match &self.kind {
            NoticeKind::Request {
                org,
                team,
                request,
                team_label,
                title,
            } => NoticeKind::Request {
                org: org.clone(),
                team: team.clone(),
                request: request.clone(),
                team_label: shown(team_label),
                title: shown(title),
            },
            NoticeKind::Device { device, label } => NoticeKind::Device {
                device: device.clone(),
                label: shown(label),
            },
            NoticeKind::Decision {
                org,
                team,
                id,
                title,
            } => NoticeKind::Decision {
                org: org.clone(),
                team: team.clone(),
                id: id.clone(),
                title: shown(title),
            },
            NoticeKind::RootChange {
                org,
                id,
                what,
                waiting,
            } => NoticeKind::RootChange {
                org: org.clone(),
                id: id.clone(),
                what: shown(what),
                waiting: *waiting,
            },
            NoticeKind::Reply {
                org,
                team,
                talk_with,
                id,
                label,
            } => NoticeKind::Reply {
                org: org.clone(),
                team: team.clone(),
                talk_with: talk_with.clone(),
                id: id.clone(),
                label: shown(label),
            },
            NoticeKind::TeamNode {
                org,
                team,
                label,
                teams,
                is_back,
            } => NoticeKind::TeamNode {
                org: org.clone(),
                team: team.clone(),
                label: shown(label),
                teams: *teams,
                is_back: *is_back,
            },
            recovery @ NoticeKind::Recovery { .. } => recovery.clone(),
        };
        Notice {
            kind,
            badge: self.badge,
        }
    }

    pub fn event(&self) -> PushEvent {
        match self.kind {
            NoticeKind::Request { .. } => PushEvent::Request,
            NoticeKind::Device { .. } => PushEvent::Device,
            NoticeKind::Decision { .. } => PushEvent::Decision,
            NoticeKind::Recovery { .. } => PushEvent::Recovery,
            NoticeKind::RootChange { .. } => PushEvent::Root,
            NoticeKind::Reply { .. } => PushEvent::Reply,
            NoticeKind::TeamNode { .. } => PushEvent::TeamNode,
        }
    }

    /// Whether a token or a browser gets it whatever kinds it names.
    pub fn is_for_everyone(&self) -> bool {
        matches!(self.kind, NoticeKind::Recovery { .. })
    }

    /// Whether a token or a browser that names `events` gets it.
    pub fn is_wanted_by(&self, events: &[PushEvent]) -> bool {
        let is_device_like = self.event() == PushEvent::Root && events.contains(&PushEvent::Device);
        self.is_for_everyone() || events.contains(&self.event()) || is_device_like
    }

    /// Notifications of one team are grouped together; the devices have a group of their own, and each
    /// conversation with an agent one.
    pub fn thread(&self) -> String {
        match &self.kind {
            NoticeKind::Request { org, team, .. } | NoticeKind::Decision { org, team, .. } => {
                format!("{org}/{team}")
            }
            NoticeKind::Device { .. } => "devices".to_owned(),
            NoticeKind::Recovery { org, .. } => format!("recovery/{org}"),
            NoticeKind::RootChange { org, .. } => format!("root/{org}"),
            NoticeKind::Reply {
                org,
                team,
                talk_with,
                ..
            } => format!("reply/{org}/{team}/{talk_with}"),
            NoticeKind::TeamNode { org, .. } => format!("team-node/{org}"),
        }
    }

    /// What replaces an earlier notification about the same thing: the request, the device, the decision,
    /// the reply, or a team node's outage and its end (the one that tells it is back replaces the one that told it was gone). A reply's id is unique only in its team, so its own is 32 hex digits of the SHA-256 of its
    /// key (`reply/<org>/<team>/<id>`): two teams' replies with the same id never replace each other, and it fits
    /// APNs' 64 bytes whatever the ids' lengths.
    pub fn collapse_id(&self) -> String {
        match &self.kind {
            NoticeKind::Request { request, .. } => request.clone(),
            NoticeKind::Device { device, .. } => device.to_string(),
            NoticeKind::Decision { id, .. } | NoticeKind::RootChange { id, .. } => id.clone(),
            NoticeKind::Recovery { org, .. } => org.to_string(),
            NoticeKind::Reply { org, team, id, .. } => {
                agency_proto::digest::sha256_hex(format!("reply/{org}/{team}/{id}").as_bytes())
                    [..32]
                    .to_owned()
            }
            NoticeKind::TeamNode { org, team, .. } => {
                agency_proto::digest::sha256_hex(format!("team-node/{org}/{team}").as_bytes())[..32]
                    .to_owned()
            }
        }
    }
}

/// The words of a recovery notice, written by the node so that an app or a browser worker that does not know
/// the kind yet still shows it: a title naming the org's id, and when it takes effect.
pub fn recovery_text(org: &Id, takes_effect_at: Option<&str>) -> (String, String) {
    let title = format!("A recovery of {org} was started");
    let body = match takes_effect_at {
        Some(at) => format!(
            "It takes effect at {at}. If you did not start it, sign any version of the org now, for example with agency root-cancel-recovery."
        ),
        None => "If you did not start it, sign any version of the org now, for example with agency root-cancel-recovery.".to_owned(),
    };
    (title, body)
}

/// The words of a held root change's notice, written by the node as a recovery's are: what waits, and where
/// to sign it. Without `what` (hidden titles), it names only the org.
pub fn root_change_text(org: &Id, what: Option<&str>) -> (String, String) {
    let title = format!("A change to {org} waits for the root key");
    let body = match what {
        Some(what) => format!("{what}. Run agency root-sign on the root key's node to sign it."),
        None => "Run agency root-sign on the root key's node to sign it.".to_owned(),
    };
    (title, body)
}

/// The most characters of a request's title in a notice, the `…` that ends a longer one included.
pub const REQUEST_TITLE_CHARS: usize = 100;

/// The title of a request's notice: the node's own words, never text another node wrote.
pub const REQUEST_NOTICE_TITLE: &str = "A request for you";

/// A request's title as a notice quotes it: whole when it fits, else cut to `REQUEST_TITLE_CHARS` with `…` at the end.
pub fn shortened(title: &str) -> String {
    if title.chars().count() <= REQUEST_TITLE_CHARS {
        return title.to_owned();
    }
    let kept: String = title.chars().take(REQUEST_TITLE_CHARS - 1).collect();
    format!("{kept}\u{2026}")
}

/// The words of a request's notice, written by the node as a recovery's are: its own title, and the team's label with
/// the request's title quoted after it. Both texts are a team node's words, so they are only ever in the body.
pub fn request_text(team_label: &str, title: &str) -> (String, String) {
    (
        REQUEST_NOTICE_TITLE.to_owned(),
        format!("{team_label}: \u{201c}{}\u{201d}", shortened(title)),
    )
}

/// How a team node's notice names the first team that waits on the node: its label when it is given, else its org and
/// team ids. The apps and the browser word the rest in the viewer's language (`PUSH_TEAM_NODE_*`).
pub fn team_node_name(org: &Id, team: &Id, label: Option<&str>) -> String {
    match label {
        Some(label) => label.to_owned(),
        None => format!("{org}/{team}"),
    }
}

/// The string an app words a team node's notice with, by whether the node is gone or back and whether more than one
/// team waits on it (`apple/Shared/<language>.lproj/Localizable.strings`).
pub fn team_node_key(teams: u32, is_back: bool) -> &'static str {
    match (is_back, teams > 1) {
        (false, false) => "PUSH_TEAM_NODE_GONE",
        (false, true) => "PUSH_TEAM_NODE_GONE_MORE",
        (true, false) => "PUSH_TEAM_NODE_BACK",
        (true, true) => "PUSH_TEAM_NODE_BACK_MORE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_notice_has_the_nodes_words_as_its_title_and_quotes_the_teams_text_in_the_body() {
        let (title, body) = request_text("App team", "Ship the release?");
        assert_eq!(title, "A request for you");
        assert_eq!(body, "App team: \u{201c}Ship the release?\u{201d}");

        // A title another node wrote, long, with a line break and a bidi override: printable first (as every adapter
        // does), then cut inside the quotes, and never in the title slot.
        let written = format!("Ship\nit\u{202e}{}", "x".repeat(200));
        let shown = agency_proto::org::printable(&written);
        let (title, body) = request_text("App", &shown);
        assert_eq!(title, "A request for you");
        assert!(!title.contains("Ship"), "{title}");
        let quoted = body
            .strip_prefix("App: \u{201c}")
            .and_then(|rest| rest.strip_suffix("\u{201d}"))
            .unwrap();
        assert!(quoted.starts_with("Ship?it?x"), "{quoted}");
        assert_eq!(quoted.chars().count(), REQUEST_TITLE_CHARS);
        assert!(quoted.ends_with('\u{2026}'), "{quoted}");
        assert_eq!(
            shortened(&"y".repeat(REQUEST_TITLE_CHARS)),
            "y".repeat(REQUEST_TITLE_CHARS),
            "one that fits is whole"
        );
    }

    #[test]
    fn a_team_node_is_named_by_its_label_or_else_by_its_ids_and_worded_by_how_many_teams_wait() {
        let (org, team) = (Id::parse("acme").unwrap(), Id::parse("app").unwrap());
        assert_eq!(team_node_name(&org, &team, None), "acme/app");
        assert_eq!(team_node_name(&org, &team, Some("App")), "App");
        assert_eq!(team_node_key(0, false), "PUSH_TEAM_NODE_GONE");
        assert_eq!(team_node_key(1, false), "PUSH_TEAM_NODE_GONE");
        assert_eq!(team_node_key(2, false), "PUSH_TEAM_NODE_GONE_MORE");
        assert_eq!(team_node_key(1, true), "PUSH_TEAM_NODE_BACK");
        assert_eq!(team_node_key(3, true), "PUSH_TEAM_NODE_BACK_MORE");
    }
}
