//! Changes to the org's definition that the owner's app asks the root's node for (docs/protocol.md, "Pending root
//! changes"): the same change a command makes on the root's node, held for the owner's `agency root-sign` when the root
//! key asks for presence, and signed at once when it does not. The request is the owner's: the route that asks has
//! admitted only the owner, so nothing here reads a device's signature. Each kind says how it changes a definition, how
//! the presence prompt and the desk name it, and the checks of its own request; holding, signing again and the limit
//! they share are the same for every kind.
use crate::change_notice::Withheld;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::pending_root::{hold, must_hold, waiting, RootChange};
use agency_proto::org::printable;
use agency_proto::root_change::{waiting_message, PendingRootAnswer, RootAnswer, RootChangeKind};
use agency_proto::{Id, OrgDefinition};
use serde::{Deserialize, Serialize};

/// A change the owner's app asked for, as it is held. `by` is the owner who asked. It is kept under the same `kind`
/// tag as every other held change, so a held change reads back as it was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum OwnerChange {
    /// `team`'s plan aims `epic` at `kpi`, or, with `replaces`, the aim moves from that KPI to `kpi` (docs/protocol.md,
    /// "An aim, from the owner's client").
    SetAim {
        by: Id,
        team: Id,
        epic: String,
        kpi: Id,
        replaces: Option<Id>,
    },
    /// The aim of `epic` at `kpi` is taken out of `team`'s plan.
    ClearAim {
        by: Id,
        team: Id,
        epic: String,
        kpi: Id,
    },
    /// `unit` gets `target`, in place of the one it has for the same KPI (docs/protocol.md, "A target, from the owner's
    /// client"). The target's own date is `target.by`.
    SetTarget {
        by: Id,
        unit: Id,
        target: agency_proto::target::Target,
    },
    /// The target of `unit` for `kpi` is taken out.
    ClearTarget { by: Id, unit: Id, kpi: Id },
    /// `unit` gets a weekly budget of `weekly_budget_usd` whole US dollars (docs/protocol.md, "A unit's budget, from the
    /// owner's client").
    #[serde(rename_all = "camelCase")]
    SetUnitBudget {
        by: Id,
        unit: Id,
        weekly_budget_usd: u32,
    },
    /// The weekly budget of `unit` is taken away.
    ClearUnitBudget { by: Id, unit: Id },
    /// `team` takes messages to its agents from devices of these custodies (docs/protocol.md, "Who may write, from the
    /// owner's client").
    SetTalkCustody {
        by: Id,
        team: Id,
        custody: Vec<agency_proto::Custody>,
    },
    /// The org states `kpi` (docs/protocol.md, "A KPI, from the owner's client").
    AddKpi {
        by: Id,
        kpi: agency_proto::outcome::Kpi,
    },
}

/// What the owner's desk shows of a held owner change beside its words (`RootChangeRef`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeskFields {
    pub team: Option<Id>,
    pub epic: Option<String>,
    pub kpi: Option<Id>,
    pub replaces: Option<Id>,
    pub unit: Option<Id>,
    pub value: Option<agency_proto::target::TargetValue>,
    pub by: Option<agency_proto::timestamp::Date>,
    pub weekly_budget_usd: Option<u32>,
    pub custody: Option<Vec<agency_proto::Custody>>,
    pub new_kpi: Option<agency_proto::outcome::Kpi>,
}

impl OwnerChange {
    /// The owner who asked.
    pub fn by(&self) -> &Id {
        match self {
            Self::SetAim { by, .. }
            | Self::ClearAim { by, .. }
            | Self::SetTarget { by, .. }
            | Self::ClearTarget { by, .. }
            | Self::SetUnitBudget { by, .. }
            | Self::ClearUnitBudget { by, .. }
            | Self::SetTalkCustody { by, .. }
            | Self::AddKpi { by, .. } => by,
        }
    }

    pub(crate) fn kind(&self) -> RootChangeKind {
        match self {
            Self::SetAim { .. } => RootChangeKind::SetAim,
            Self::ClearAim { .. } => RootChangeKind::ClearAim,
            Self::SetTarget { .. } => RootChangeKind::SetTarget,
            Self::ClearTarget { .. } => RootChangeKind::ClearTarget,
            Self::SetUnitBudget { .. } => RootChangeKind::SetUnitBudget,
            Self::ClearUnitBudget { .. } => RootChangeKind::ClearUnitBudget,
            Self::SetTalkCustody { .. } => RootChangeKind::SetTalkCustody,
            Self::AddKpi { .. } => RootChangeKind::AddKpi,
        }
    }

    /// Makes the change in `body`, with the checks the commands make.
    pub(crate) fn apply(&self, body: &mut OrgDefinition) -> Result<()> {
        match self {
            Self::SetAim {
                team,
                epic,
                kpi,
                replaces,
                ..
            } => crate::kpis::put_aim(body, team, epic, kpi, replaces.as_ref()),
            Self::ClearAim {
                team, epic, kpi, ..
            } => crate::kpis::drop_aim(body, team, epic, kpi).map_err(|error| {
                // An aim that is not there is a state the change cannot take, as for a repeat.
                if error.kind == ErrorKind::NotFound && body.team(team).is_some() {
                    Error::new(ErrorKind::Conflict, error.message)
                } else {
                    error
                }
            }),
            Self::SetTarget { unit, target, .. } => {
                crate::targets::put_target(body, unit, target.clone())
            }
            Self::ClearTarget { unit, kpi, .. } => crate::targets::drop_target(body, unit, kpi),
            Self::SetUnitBudget {
                unit,
                weekly_budget_usd,
                ..
            } => crate::unit_budget_changes::apply(body, unit, Some(*weekly_budget_usd)),
            Self::ClearUnitBudget { unit, .. } => {
                crate::unit_budget_changes::apply(body, unit, None)
            }
            Self::SetTalkCustody { team, custody, .. } => {
                crate::talk_custody_changes::apply(body, team, custody)
            }
            Self::AddKpi { kpi, .. } => crate::kpis::put_kpi(body, kpi.clone()),
        }
    }

    /// Whether the change waits for `agency root-sign` even where the root key signs without asking: one that lets
    /// browsers write to a team's agents, judged against `current`, the org's definition now.
    pub(crate) fn needs_presence(&self, current: &OrgDefinition) -> bool {
        match self {
            Self::SetTalkCustody { team, custody, .. } => {
                crate::talk_custody_changes::needs_presence(current, team, custody)
            }
            _ => false,
        }
    }

    /// Whether the version it makes is checked against the nodes of the org at signing. Taking something out never
    /// needs a field a node may not read.
    pub(crate) fn may_need_a_capability(&self) -> bool {
        match self {
            Self::SetAim { .. }
            | Self::SetTarget { .. }
            | Self::SetUnitBudget { .. }
            | Self::SetTalkCustody { .. }
            | Self::AddKpi { .. } => true,
            Self::ClearAim { .. } | Self::ClearTarget { .. } | Self::ClearUnitBudget { .. } => {
                false
            }
        }
    }

    /// The words of the change, naming each KPI and unit by its label in `current`, the org's definition now, or by its id
    /// when there is none to read. A project and a label are text someone wrote, so each is quoted, shown printable, and
    /// has its own quote and backslash escaped: it can never end the quote and read as another change in a presence
    /// prompt (RED-116).
    pub(crate) fn words(&self, current: Option<&OrgDefinition>) -> String {
        let label = |kpi: &Id| {
            let named = current.and_then(|body| body.kpis.iter().find(|one| &one.id == kpi));
            named.map_or_else(|| kpi.to_string(), |one| one.label.clone())
        };
        match self {
            Self::SetAim {
                team,
                epic,
                kpi,
                replaces: None,
                ..
            } => format!(
                "aim project {} of team {team} at {}",
                quoted(epic),
                quoted(&label(kpi))
            ),
            Self::SetAim {
                team,
                epic,
                kpi,
                replaces: Some(old),
                ..
            } => format!(
                "change the aim of project {} of team {team} from {} to {}",
                quoted(epic),
                quoted(&label(old)),
                quoted(&label(kpi))
            ),
            Self::ClearAim {
                team, epic, kpi, ..
            } => format!(
                "take the aim {} off project {} of team {team}",
                quoted(&label(kpi)),
                quoted(epic)
            ),
            Self::SetTarget { unit, target, .. } => {
                crate::targets::words(unit, &target.kpi, Some(target), current)
            }
            Self::ClearTarget { unit, kpi, .. } => crate::targets::words(unit, kpi, None, current),
            Self::SetUnitBudget {
                unit,
                weekly_budget_usd,
                ..
            } => crate::unit_budget_changes::words(unit, Some(*weekly_budget_usd), current),
            Self::ClearUnitBudget { unit, .. } => {
                crate::unit_budget_changes::words(unit, None, current)
            }
            Self::SetTalkCustody { team, custody, .. } => {
                crate::talk_custody_changes::words(team, custody, current)
            }
            Self::AddKpi { kpi, .. } => crate::kpi_changes::words(kpi),
        }
    }

    /// What a push says of the change, where it withholds what the words say: the same as of a version that an agent signed
    /// (`change_notice`). `None` where the words hold nothing that is withheld.
    pub(crate) fn told(&self) -> Option<String> {
        match self {
            Self::SetAim { team, .. } | Self::ClearAim { team, .. } => {
                Some(Withheld::Plan.words(team.as_str()))
            }
            Self::SetTarget { unit, .. } | Self::ClearTarget { unit, .. } => {
                Some(Withheld::Targets.words(unit.as_str()))
            }
            Self::AddKpi { kpi, .. } => Some(Withheld::AddedKpi.words(kpi.id.as_str())),
            Self::SetUnitBudget { .. }
            | Self::ClearUnitBudget { .. }
            | Self::SetTalkCustody { .. } => None,
        }
    }

    pub(crate) fn desk(&self) -> DeskFields {
        match self {
            Self::SetAim {
                team,
                epic,
                kpi,
                replaces,
                ..
            } => DeskFields {
                team: Some(team.clone()),
                epic: Some(printable(epic)),
                kpi: Some(kpi.clone()),
                replaces: replaces.clone(),
                ..DeskFields::default()
            },
            Self::ClearAim {
                team, epic, kpi, ..
            } => DeskFields {
                team: Some(team.clone()),
                epic: Some(printable(epic)),
                kpi: Some(kpi.clone()),
                ..DeskFields::default()
            },
            Self::SetTarget { unit, target, .. } => DeskFields {
                kpi: Some(target.kpi.clone()),
                unit: Some(unit.clone()),
                value: Some(target.value.clone()),
                by: Some(target.by.clone()),
                ..DeskFields::default()
            },
            Self::ClearTarget { unit, kpi, .. } => DeskFields {
                kpi: Some(kpi.clone()),
                unit: Some(unit.clone()),
                ..DeskFields::default()
            },
            Self::SetUnitBudget {
                unit,
                weekly_budget_usd,
                ..
            } => DeskFields {
                unit: Some(unit.clone()),
                weekly_budget_usd: Some(*weekly_budget_usd),
                ..DeskFields::default()
            },
            Self::ClearUnitBudget { unit, .. } => DeskFields {
                unit: Some(unit.clone()),
                ..DeskFields::default()
            },
            Self::SetTalkCustody { team, custody, .. } => DeskFields {
                team: Some(team.clone()),
                custody: Some(custody.clone()),
                ..DeskFields::default()
            },
            Self::AddKpi { kpi, .. } => DeskFields {
                new_kpi: Some(kpi.clone()),
                ..DeskFields::default()
            },
        }
    }

    /// The version it makes after `doc`, checked again against what the org is now.
    pub(crate) fn next_body(
        &self,
        node: &Node,
        doc: &agency_proto::org::SignedOrg,
    ) -> Result<OrgDefinition> {
        let mut body = OrgDefinition::successor_of(doc, node.now_text());
        self.apply(&mut body)?;
        if self.may_need_a_capability() {
            crate::capabilities::check_before_signing(node, &doc.body, &body)?;
        }
        Ok(body)
    }
}

/// A text someone wrote, quoted for a prompt: made printable, with a quote and a backslash escaped.
pub(crate) fn quoted(text: &str) -> String {
    let shown = printable(text);
    format!("\"{}\"", shown.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The owner's request: refused on a node that does not hold the org's root key, then checked by `checks` (the kind's
/// own refusals, against the definition now), made on a copy of the next version with the checks the commands make and
/// against the nodes that must read it, then held for `agency root-sign` (`RootAnswer::Pending`) or, when the root key
/// signs without asking, signed at once. The same request again while one waits answers the same handle.
///
/// From the read of the definition to the held file, or to the version signed at once, it holds the lock of the org's
/// versions: two requests at once wait for each other, so that neither passes the limit or holds the change the other
/// is holding on a count or a list read before the other wrote.
pub(crate) fn request(
    node: &Node,
    org: &Id,
    change: OwnerChange,
    checks: impl FnOnce(&OrgDefinition) -> Result<()>,
) -> Result<RootAnswer> {
    // An org this node does not have is refused before its lock file is made.
    crate::orgs::load(node, org).map_err(|_| Error::not_found("not found"))?;
    let versions = crate::orgs::hold_versions(node, org)?;
    let current = crate::orgs::load(node, org).map_err(|_| Error::not_found("not found"))?;
    if !crate::orgs::is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("this node does not hold the root key of {org}"),
        ));
    }
    checks(&current.body)?;
    let mut trial = OrgDefinition::successor_of(&current, node.now_text());
    change.apply(&mut trial)?;
    crate::capabilities::check_before_signing(node, &current.body, &trial)?;
    // A change that lets browsers write is held whatever the root key asks (`needs_presence`): this line is what keeps
    // a browser key from widening who writes to agents.
    if !must_hold(node, &current) && !change.needs_presence(&current.body) {
        let doc = crate::orgs::amend_with_held(
            node,
            org,
            &versions,
            |body| change.apply(body),
            |_| Ok(()),
        )?;
        return Ok(RootAnswer::Signed(Box::new(doc)));
    }
    let held = RootChange::Owner(change);
    let same = waiting(node)?
        .into_iter()
        .find(|one| &one.org == org && one.change == held);
    match same {
        Some(one) => Ok(RootAnswer::Pending(PendingRootAnswer {
            pending: one.id,
            message: waiting_message(),
        })),
        None => hold(node, org, held),
    }
}

#[cfg(test)]
mod quoted_tests {
    use super::quoted;

    #[test]
    fn a_text_is_quoted_with_its_quote_and_backslash_escaped() {
        assert_eq!(quoted("app#10"), r#""app#10""#);
        assert_eq!(quoted(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quoted(r"a\b"), r#""a\\b""#);
        assert_eq!(quoted(r#"\""#), r#""\\\"""#);
    }

    #[test]
    fn every_character_that_hides_or_reorders_a_line_is_shown_as_a_question_mark() {
        assert_eq!(quoted("a\nb\u{202e}c\u{200b}d"), r#""a?b?c?d""#);
    }

    /// A held change is a file of the node's store for up to seven days, so each owner change is written under the
    /// `kind` tag of every held change and reads back to the same bytes, whatever release wrote it.
    #[test]
    fn a_held_owner_change_reads_back_to_the_bytes_it_was_written_in() {
        use crate::pending_root::{PendingRootChange, RootChange};
        let kept = [
            r#"{"id":"h1","org":"acme","receivedAt":"2026-12-02T10:00:00Z","order":3,"change":{"kind":"setAim","by":"alice","team":"app","epic":"app#10","kpi":"activation","replaces":null}}"#,
            r#"{"id":"h2","org":"acme","receivedAt":"2026-12-02T10:00:01Z","order":4,"change":{"kind":"setAim","by":"alice","team":"app","epic":"app#10","kpi":"retention","replaces":"activation"},"signedVersion":7}"#,
            r#"{"id":"h3","org":"acme","receivedAt":"2026-12-02T10:00:02Z","order":5,"change":{"kind":"clearAim","by":"alice","team":"app","epic":"free text \"x\"","kpi":"activation"}}"#,
            r#"{"id":"h4","org":"acme","receivedAt":"2026-12-02T10:00:03Z","order":6,"change":{"kind":"addKpi","by":"alice","kpi":{"id":"signups","label":"Sign-ups","kind":"product","unit":"count","goodWhen":"higher"}}}"#,
        ];
        for text in kept {
            let held: PendingRootChange = serde_json::from_str(text).unwrap();
            assert!(matches!(held.change, RootChange::Owner(_)), "{text}");
            assert_eq!(serde_json::to_string(&held).unwrap(), text);
        }
        let unknown = r#"{"kind":"setNothing","by":"alice"}"#;
        assert!(
            serde_json::from_str::<RootChange>(unknown).is_err(),
            "a kind it does not know is refused, never taken as another"
        );
    }

    /// A project's name to take out may be any text an aim has: the desk shows it printable, as the prompt does.
    #[test]
    fn the_desk_shows_a_projects_name_printable() {
        use crate::pending_root::{PendingRootChange, RootChange};
        let id = |raw: &str| agency_proto::Id::parse(raw).unwrap();
        let held = PendingRootChange {
            id: "h1".into(),
            org: id("acme"),
            received_at: "2026-12-02T10:00:00Z".into(),
            order: 1,
            change: RootChange::Owner(super::OwnerChange::ClearAim {
                by: id("alice"),
                team: id("app"),
                epic: "app\u{202e}#10\nnext".into(),
                kpi: id("activation"),
            }),
            signed_version: None,
            signing: None,
            approvals: vec![],
        };
        assert_eq!(held.as_ref_for_desk().epic.as_deref(), Some("app?#10?next"));
    }

    /// The desk shows what each kind of change names, and nothing it does not carry.
    #[test]
    fn the_desk_shows_what_each_kind_of_change_names_and_nothing_else() {
        use super::{DeskFields, OwnerChange};
        use agency_proto::target::{Target, TargetValue};
        use agency_proto::timestamp::Date;
        let id = |raw: &str| agency_proto::Id::parse(raw).unwrap();
        let by = id("alice");
        let target = Target::new(
            id("activation"),
            TargetValue::parse("41.5").unwrap(),
            Date::parse("2027-03-31").unwrap(),
        );
        let signups = agency_proto::outcome::Kpi {
            id: id("signups"),
            label: "Sign-ups".into(),
            kind: agency_proto::outcome::KpiKind::Product,
            unit: agency_proto::outcome::KpiUnit::Count,
            good_when: agency_proto::outcome::GoodWhen::Higher,
            shown_to_teams: false,
        };
        let (team, kpi, unit) = (Some(id("app")), Some(id("activation")), Some(id("dev")));
        let epic = Some("app#10".to_owned());
        let cases = [
            (
                OwnerChange::SetAim {
                    by: by.clone(),
                    team: id("app"),
                    epic: "app#10".into(),
                    kpi: id("activation"),
                    replaces: Some(id("retention")),
                },
                DeskFields {
                    team: team.clone(),
                    epic: epic.clone(),
                    kpi: kpi.clone(),
                    replaces: Some(id("retention")),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::ClearAim {
                    by: by.clone(),
                    team: id("app"),
                    epic: "app#10".into(),
                    kpi: id("activation"),
                },
                DeskFields {
                    team: team.clone(),
                    epic,
                    kpi: kpi.clone(),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::SetTarget {
                    by: by.clone(),
                    unit: id("dev"),
                    target: target.clone(),
                },
                DeskFields {
                    kpi: kpi.clone(),
                    unit: unit.clone(),
                    value: Some(target.value.clone()),
                    by: Some(target.by.clone()),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::ClearTarget {
                    by: by.clone(),
                    unit: id("dev"),
                    kpi: id("activation"),
                },
                DeskFields {
                    kpi,
                    unit: unit.clone(),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::SetUnitBudget {
                    by: by.clone(),
                    unit: id("dev"),
                    weekly_budget_usd: 500,
                },
                DeskFields {
                    unit: unit.clone(),
                    weekly_budget_usd: Some(500),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::ClearUnitBudget {
                    by: by.clone(),
                    unit: id("dev"),
                },
                DeskFields {
                    unit,
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::AddKpi {
                    by: by.clone(),
                    kpi: signups.clone(),
                },
                DeskFields {
                    new_kpi: Some(signups),
                    ..DeskFields::default()
                },
            ),
            (
                OwnerChange::SetTalkCustody {
                    by,
                    team: id("app"),
                    custody: vec![
                        agency_proto::Custody::Hardware,
                        agency_proto::Custody::Browser,
                    ],
                },
                DeskFields {
                    team,
                    custody: Some(vec![
                        agency_proto::Custody::Hardware,
                        agency_proto::Custody::Browser,
                    ]),
                    ..DeskFields::default()
                },
            ),
        ];
        for (change, shown) in cases {
            assert_eq!(change.desk(), shown, "{:?}", change.kind());
        }
    }
}
