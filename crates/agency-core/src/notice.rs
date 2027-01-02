//! What a push notification is about, and what it may say (docs/protocol.md, "Push notifications").
//! A title or label is `None` when the node leaves it out (`push.hideTitles`) or when there is none;
//! the adapter then sends the wording that names no title.
use crate::change_notice::counted_rest;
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
        /// Whether the node stopped while it applied it, so that nobody can know if it took effect: it is then told
        /// so, and not as refused.
        is_outcome_unknown: bool,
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
    /// The root's node signed a held change on an approval from one of the owner's devices (`held_approvals`): an id
    /// derived from the change's handle (never the handle), the device's id, the version, and what it changed (absent
    /// when the node hides titles). Told to every device of the owner, whatever kinds it names, so that each of them
    /// learns what another approved.
    RootApproved {
        org: Id,
        id: String,
        device: Id,
        version: u64,
        what: Option<String>,
        /// Whether the version was signed. Not known while this node cannot read it: the notice then says that it may have
        /// been, and the whole one takes its place once it can.
        is_known: bool,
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
    /// An agent's unit key signed a version of the org that the root's node took (docs/protocol.md, "An agent-held
    /// delegation"): the org, the unit and the agent by id, the agent's label as the org's definition gives it, and the
    /// first changes in words the node wrote from the difference. The label and the words are absent when the node
    /// hides titles; the words are never the agent's own. `is_removal` marks the notice of a version that removes
    /// something, which is told apart from the others of the same hour.
    Unit {
        org: Id,
        unit: Id,
        agent: Id,
        label: Option<String>,
        what: Option<String>,
        is_removal: bool,
    },
    /// A unit broke a rule of a plugin whose attachment names `notify`: the org, the unit and the plugin by id, and the
    /// unit's label from the definition (absent when the node hides titles). `rule` is never in a payload or the collapse
    /// id, which is of the plugin: no notice names the rule, a measure, a limit or a part of a read.
    Rule {
        org: Id,
        unit: Id,
        plugin: Id,
        rule: Id,
        label: Option<String>,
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
                is_outcome_unknown,
            } => NoticeKind::Decision {
                org: org.clone(),
                team: team.clone(),
                id: id.clone(),
                title: shown(title),
                is_outcome_unknown: *is_outcome_unknown,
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
            NoticeKind::Unit {
                org,
                unit,
                agent,
                label,
                what,
                is_removal,
            } => NoticeKind::Unit {
                org: org.clone(),
                unit: unit.clone(),
                agent: agent.clone(),
                label: shown(label),
                what: shown(what),
                is_removal: *is_removal,
            },
            NoticeKind::Rule {
                org,
                unit,
                plugin,
                rule,
                label,
            } => NoticeKind::Rule {
                org: org.clone(),
                unit: unit.clone(),
                plugin: plugin.clone(),
                rule: rule.clone(),
                label: shown(label),
            },
            recovery @ NoticeKind::Recovery { .. } => recovery.clone(),
            NoticeKind::RootApproved {
                org,
                id,
                device,
                version,
                what,
                is_known,
            } => NoticeKind::RootApproved {
                org: org.clone(),
                id: id.clone(),
                device: device.clone(),
                version: *version,
                what: shown(what),
                is_known: *is_known,
            },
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
            NoticeKind::RootChange { .. } | NoticeKind::RootApproved { .. } => PushEvent::Root,
            NoticeKind::Reply { .. } => PushEvent::Reply,
            NoticeKind::TeamNode { .. } => PushEvent::TeamNode,
            NoticeKind::Unit { .. } => PushEvent::Unit,
            NoticeKind::Rule { .. } => PushEvent::Rule,
        }
    }

    /// Whether a token or a browser gets it whatever kinds it names.
    pub fn is_for_everyone(&self) -> bool {
        matches!(
            self.kind,
            NoticeKind::Recovery { .. } | NoticeKind::RootApproved { .. }
        )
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
            NoticeKind::RootChange { org, .. } | NoticeKind::RootApproved { org, .. } => {
                format!("root/{org}")
            }
            NoticeKind::Reply {
                org,
                team,
                talk_with,
                ..
            } => format!("reply/{org}/{team}/{talk_with}"),
            NoticeKind::TeamNode { org, .. } => format!("team-node/{org}"),
            NoticeKind::Unit { org, unit, .. } => format!("unit/{org}/{unit}"),
            NoticeKind::Rule { org, unit, .. } => format!("rule/{org}/{unit}"),
        }
    }

    /// What its words say of the changes they do not name ("; and 3 more"), where they say so: a sender that has to
    /// shorten them keeps it.
    pub fn counted_rest(&self) -> Option<&str> {
        match &self.kind {
            NoticeKind::RootChange { what, .. } | NoticeKind::Unit { what, .. } => {
                what.as_deref().and_then(counted_rest)
            }
            _ => None,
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
            NoticeKind::RootApproved { id, version, .. } => {
                agency_proto::digest::sha256_hex(format!("approved/{id}/{version}").as_bytes())
                    [..32]
                    .to_owned()
            }
            NoticeKind::Reply { org, team, id, .. } => {
                agency_proto::digest::sha256_hex(format!("reply/{org}/{team}/{id}").as_bytes())
                    [..32]
                    .to_owned()
            }
            NoticeKind::TeamNode { org, team, .. } => {
                agency_proto::digest::sha256_hex(format!("team-node/{org}/{team}").as_bytes())[..32]
                    .to_owned()
            }
            NoticeKind::Unit {
                org,
                unit,
                is_removal,
                ..
            } => agency_proto::digest::sha256_hex(
                format!("unit/{org}/{unit}/{is_removal}").as_bytes(),
            )[..32]
                .to_owned(),
            // Of the plugin, not the rule: the payload never names the rule, and an id of it beside the payload's org,
            // unit and plugin could be read back by trying the few names a plugin's rules have.
            NoticeKind::Rule {
                org, unit, plugin, ..
            } => agency_proto::digest::sha256_hex(format!("rule/{org}/{unit}/{plugin}").as_bytes())
                [..32]
                .to_owned(),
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

/// The words of the notice of a decision that may have taken effect, written by the node as a recovery's are, so that an
/// app that has no string for it still shows it. The title is a team's text, so it is quoted.
pub fn outcome_unknown_text(title: Option<&str>) -> String {
    match title {
        Some(title) => format!(
            "Not known if the decision \u{201c}{}\u{201d} took effect",
            shortened(title)
        ),
        None => "Not known if a decision took effect".to_owned(),
    }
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

/// The words of the notice that a held change was signed on a device's approval, written by the node as a recovery's
/// are: the org, the device, what to do when the owner did not approve it, and what changed (left out when the node hides
/// titles). What to do comes first, so that a text cut short still says it. Where it is not known that the change was
/// signed (`is_known`), the title says that it may have been, and the body where to look.
pub fn approved_text(
    org: &Id,
    device: &Id,
    what: Option<&str>,
    is_known: bool,
) -> (String, String) {
    let signed = if is_known {
        "was signed"
    } else {
        "may have been signed"
    };
    let title = format!("A change to {org} {signed} on device {device}'s approval");
    let unless = "If you did not approve it, remove that device now.";
    let body = match what {
        _ if !is_known => {
            format!("{unless} This node cannot read the version yet: look at the history of {org}.")
        }
        Some(what) => format!("{unless} What it changed: {}.", printable(what)),
        None => unless.to_owned(),
    };
    (title, body)
}

/// The words of an agent's version notice, written by the node as a recovery's are, so that an app or a browser worker
/// that does not know the kind still shows it: who changed which unit, and what, or where to read it when the node
/// hides titles. The agent is named by its label, else by its id.
pub fn unit_text(
    org: &Id,
    unit: &Id,
    agent: &Id,
    label: Option<&str>,
    what: Option<&str>,
    is_removal: bool,
) -> (String, String) {
    let name = label.map_or_else(|| agent.to_string(), str::to_owned);
    let verb = if is_removal {
        "removed something below"
    } else {
        "changed"
    };
    let title = format!("{name} {verb} {unit} of {org}");
    let body = match what {
        Some(what) => format!(
            "{what}. See `agency audit` for all of it, and `agency unit-take-back` to undo it."
        ),
        None => {
            "See `agency audit` for what it was, and `agency unit-take-back` to undo it.".to_owned()
        }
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
    fn an_agents_version_notice_is_printable_whatever_the_label_and_the_words_hold() {
        let kind = NoticeKind::Unit {
            org: Id::parse("acme").unwrap(),
            unit: Id::parse("dev").unwrap(),
            agent: Id::parse("scout").unwrap(),
            label: Some("Sc\u{202e}out\nTwo".into()),
            what: Some("add agent x\u{200b}y\r\nremove agent z".into()),
            is_removal: true,
        };
        let shown = Notice { kind, badge: 0 }.printable();
        let NoticeKind::Unit { label, what, .. } = shown.kind else {
            unreachable!()
        };
        let all = format!("{} {}", label.unwrap(), what.unwrap());
        assert!(
            all.chars()
                .all(|one| !one.is_control() && !agency_proto::org::is_hidden_char(one)),
            "{all:?}"
        );
        assert!(!all.contains('\n') && !all.contains('\u{202e}'), "{all:?}");
    }

    #[test]
    fn an_agents_version_notice_is_a_kind_of_its_own_grouped_by_unit_and_replaced_by_one_of_its_kind(
    ) {
        let unit = |name: &str, is_removal: bool| Notice {
            kind: NoticeKind::Unit {
                org: Id::parse("acme").unwrap(),
                unit: Id::parse(name).unwrap(),
                agent: Id::parse("scout").unwrap(),
                label: None,
                what: None,
                is_removal,
            },
            badge: 0,
        };
        let change = unit("dev", false);
        assert_eq!(change.event(), PushEvent::Unit);
        assert!(change.is_wanted_by(&[PushEvent::Unit]));
        assert!(
            !change.is_wanted_by(&[PushEvent::Request, PushEvent::Root]),
            "only a token that names the kind"
        );
        assert_eq!(change.thread(), "unit/acme/dev");
        assert_ne!(
            change.thread(),
            unit("qa", false).thread(),
            "one thread for each unit"
        );
        assert_eq!(change.collapse_id().len(), 32);
        assert_eq!(change.collapse_id(), unit("dev", false).collapse_id());
        assert_ne!(
            change.collapse_id(),
            unit("dev", true).collapse_id(),
            "a removal does not replace a change"
        );
        assert_ne!(
            change.collapse_id(),
            unit("qa", false).collapse_id(),
            "nor another unit's"
        );
    }

    proptest::proptest! {
        /// For every label and every words, whatever characters they hold: what a notice of an agent's version says is
        /// printable, so that a lock screen never shows a line that hides or reorders text.
        #[test]
        fn what_an_agents_version_notice_says_is_printable_for_any_text(
            label in ".{0,60}",
            words in ".{0,200}",
            is_removal in proptest::bool::ANY,
        ) {
            let kind = NoticeKind::Unit {
                org: Id::parse("acme").unwrap(),
                unit: Id::parse("dev").unwrap(),
                agent: Id::parse("scout").unwrap(),
                label: Some(label),
                what: Some(words),
                is_removal,
            };
            let NoticeKind::Unit { label, what, .. } = (Notice { kind, badge: 0 }).printable().kind else {
                unreachable!()
            };
            for text in [label.unwrap(), what.unwrap()] {
                proptest::prop_assert!(
                    text.chars().all(|one| !one.is_control() && !agency_proto::org::is_hidden_char(one)),
                    "{text:?}"
                );
            }
        }
    }

    #[test]
    fn an_agents_version_notice_names_who_changed_which_unit_and_whether_it_removed_something() {
        let (org, unit, agent) = (
            Id::parse("acme").unwrap(),
            Id::parse("dev").unwrap(),
            Id::parse("scout").unwrap(),
        );
        let (title, body) = unit_text(
            &org,
            &unit,
            &agent,
            Some("Scout"),
            Some("add agent w1"),
            false,
        );
        assert_eq!(title, "Scout changed dev of acme");
        assert!(body.starts_with("add agent w1. "), "{body}");
        let (title, _) = unit_text(&org, &unit, &agent, None, None, true);
        assert_eq!(
            title, "scout removed something below dev of acme",
            "the id when there is no label"
        );
        let (_, body) = unit_text(&org, &unit, &agent, None, None, false);
        assert!(
            body.contains("agency audit") && body.contains("agency unit-take-back"),
            "{body}"
        );
        assert!(
            !body.starts_with('.'),
            "no words, no stray full stop: {body}"
        );
    }

    #[test]
    fn an_approval_notice_says_first_what_to_do_and_then_what_changed() {
        let (org, device) = (Id::parse("acme").unwrap(), Id::parse("d-phone").unwrap());
        let unless = "If you did not approve it, remove that device now.";
        let signed = "A change to acme was signed on device d-phone's approval";
        for (what, body) in [
            (
                Some("let browsers write"),
                format!("{unless} What it changed: let browsers write."),
            ),
            (None, unless.to_owned()),
        ] {
            assert_eq!(
                approved_text(&org, &device, what, true),
                (signed.to_owned(), body)
            );
        }
        let look = "This node cannot read the version yet: look at the history of acme.";
        assert_eq!(
            approved_text(&org, &device, None, false),
            (
                "A change to acme may have been signed on device d-phone's approval".to_owned(),
                format!("{unless} {look}")
            )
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
