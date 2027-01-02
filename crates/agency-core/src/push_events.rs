//! The notifications that are not about a request: a device that asks to be added, a decision of the
//! owner's that the team's node refused, and a recovery of an org the owner is the root of. Each is told
//! once, by its key in the notified list.
use crate::client::{decision_log, MAX_LOG_LIMIT};
use crate::devices::pending_requests;
use crate::error::Result;
use crate::node::Node;
use crate::notice::{Notice, NoticeKind};
use crate::orgs::recovery_takes_effect;
use crate::pending_root::notes;
use crate::push::Candidate;
use crate::push_versions::UnreadVersion;
use agency_proto::client::DecisionState;
use agency_proto::refusal::RefusalCode;
use agency_proto::{clock, Id};
use std::collections::BTreeSet;

/// The devices waiting to be added, by their device id (`d-` and the pairing code). A device that asks
/// again with the same key is the same one.
pub(crate) fn device_candidates(node: &Node, is_hidden: bool) -> Vec<Candidate> {
    let Ok(requests) = pending_requests(node) else {
        return vec![];
    };
    requests
        .into_iter()
        .map(|request| Candidate {
            key: format!("device/{}", request.device_id),
            notice: Notice {
                kind: NoticeKind::Device {
                    device: request.device_id,
                    label: (!is_hidden).then_some(request.label),
                },
                badge: 0,
            },
        })
        .collect()
}

/// Whether the refusal says that nobody can know if the decision took effect.
fn is_outcome_unknown(state: &DecisionState) -> bool {
    matches!(state, DecisionState::Refused { code: Some(code), .. } if code == RefusalCode::EnvelopeCutShort.as_str())
}

/// The decisions in the log whose state is now `refused`, by decision id. One that was queued and is
/// refused later is new when it is first seen refused.
pub(crate) fn decision_candidates(node: &Node, is_hidden: bool) -> Result<Vec<Candidate>> {
    Ok(decision_log(node, Some(MAX_LOG_LIMIT))?
        .entries
        .into_iter()
        .filter(|entry| matches!(entry.state, DecisionState::Refused { .. }))
        .map(|entry| Candidate {
            key: format!("decision/{}", entry.id),
            notice: Notice {
                kind: NoticeKind::Decision {
                    org: entry.org,
                    team: entry.team,
                    id: entry.id,
                    title: entry.title.filter(|_| !is_hidden),
                    is_outcome_unknown: is_outcome_unknown(&entry.state),
                },
                badge: 0,
            },
        })
        .collect())
}

/// The recoveries that wait in orgs whose root is this node's account, by org and the start's version. A
/// recovery is told even on a node's first pass, which records the rest unsent: the owner can cancel it only
/// while it waits.
pub(crate) fn recovery_candidates(node: &Node) -> Result<Vec<Candidate>> {
    let account = node.account();
    let mut candidates = vec![];
    for doc in node.store().read_orgs()? {
        if doc.body.root.account != account || doc.body.root.pending.is_none() {
            continue;
        }
        candidates.push(Candidate {
            key: format!("recovery/{}/{}", doc.body.org, doc.body.version),
            notice: Notice {
                kind: NoticeKind::Recovery {
                    org: doc.body.org.clone(),
                    started_at: node
                        .store()
                        .recovery_started(&doc.body.org, doc.body.version)?,
                    takes_effect_at: recovery_takes_effect(node, &doc)?.map(clock::format),
                },
                badge: 0,
            },
        });
    }
    Ok(candidates)
}

/// What stands after the kind in the key of a notice that says less than it will, since a version it rests on cannot be
/// read. It leaves the key of the whole one free: once the version can be read, the whole one is news and takes its place
/// (they have one `collapse_id`).
const UNREAD: &str = "-unread";

fn root_key(id: &str, is_whole: bool) -> String {
    let unread = if is_whole { "" } else { UNREAD };
    format!("root{unread}/{id}")
}

fn approved_key(id: &str, version: u64, is_whole: bool) -> String {
    let unread = if is_whole { "" } else { UNREAD };
    format!("approved{unread}/{id}/{version}")
}

/// The key of the whole notice, for the `key` of one that says less.
pub(crate) fn whole_key(key: &str) -> Option<String> {
    ["root", "approved"].into_iter().find_map(|kind| {
        let rest = key.strip_prefix(kind)?.strip_prefix(UNREAD)?;
        rest.starts_with('/').then(|| format!("{kind}{rest}"))
    })
}

/// Whether the warning that the change of `id` was signed in `version` on a device's approval is still to be sent: only
/// that it may have been was told, or a destination is to be sent the whole one again.
pub(crate) fn is_warning_owed(node: &Node, id: &str, version: u64) -> Result<bool> {
    let whole = approved_key(id, version, true);
    let told = node.store().notified()?.unwrap_or_default();
    let is_told = |key: &str| told.iter().any(|one| one == key);
    if is_told(&approved_key(id, version, false)) && !is_told(&whole) {
        return Ok(true);
    }
    Ok(node
        .store()
        .push_retries()?
        .iter()
        .any(|one| one.key == whole))
}

/// Whether the notice of `key` is no news: it was told, or the whole one was, which it must not take the place of.
pub(crate) fn is_told(key: &str, notified: &[String]) -> bool {
    let has = |key: &str| notified.iter().any(|one| one == key);
    has(key) || whole_key(key).is_some_and(|whole| has(&whole))
}

/// The changes held for the owner's `agency root-sign`, by handle. Each is told once, like a device request.
pub(crate) fn root_change_candidates(
    node: &Node,
    is_hidden: bool,
    unread: &mut BTreeSet<UnreadVersion>,
) -> Result<Vec<Candidate>> {
    let held = crate::pending_root::waiting_or(node, &mut notes(unread))?;
    let count = |org: &agency_proto::Id| {
        let in_org = held.iter().filter(|one| &one.org == org).count();
        u32::try_from(in_org).unwrap_or(u32::MAX)
    };
    let counted: Vec<(u32, crate::pending_root::PendingRootChange)> = held
        .iter()
        .map(|one| (count(&one.org), one.clone()))
        .collect();
    let candidates = counted
        .into_iter()
        .map(|(waiting, one)| {
            let id = one.notice_id();
            let what = if is_hidden {
                Ok(None)
            } else {
                one.what_in_a_push(node)
            };
            let (key, what) = match what {
                Ok(what) => (root_key(&id, true), what),
                Err(version) => {
                    unread.insert(version);
                    (root_key(&id, false), None)
                }
            };
            Candidate {
                key,
                notice: Notice {
                    kind: NoticeKind::RootChange {
                        what,
                        id,
                        org: one.org,
                        waiting,
                    },
                    badge: 0,
                },
            }
        })
        .collect();
    Ok(candidates)
}

/// The held changes the root's node signed on a device's approval, by handle and version: each is told once, to every
/// device of the owner (`NoticeKind::RootApproved`). While the version cannot be read, that it may have been signed is told.
pub(crate) fn approval_candidates(
    node: &Node,
    is_hidden: bool,
    unread: &mut BTreeSet<UnreadVersion>,
) -> Result<Vec<Candidate>> {
    let mut candidates = vec![];
    for (change, spent) in crate::held_approvals::spent(node, &mut notes(unread))? {
        let id = change.notice_id();
        candidates.extend(spent.into_iter().map(|spent| {
            Candidate {
                key: approved_key(&id, spent.version, spent.is_known),
                notice: Notice {
                    kind: NoticeKind::RootApproved {
                        org: change.org.clone(),
                        id: id.clone(),
                        device: spent.device,
                        version: spent.version,
                        what: change
                            .what_alone_in_a_push()
                            .filter(|_| spent.is_known && !is_hidden),
                        is_known: spent.is_known,
                    },
                    badge: 0,
                },
            }
        }));
    }
    Ok(candidates)
}

/// How many of the newest replies are candidates: fewer than the keys kept of the kind, so that a reply whose key was
/// trimmed is never one again.
pub(crate) const REPLIES_CONSIDERED: usize = crate::push::NOTIFIED_KEPT / 2;

/// The agents' replies to the owner, by team and reply id, the newest `REPLIES_CONSIDERED`. A held reply is told as a
/// reply: the agent answered, and the conversation shows it held. The notice names the agent by the label its team
/// gives (none when the node hides titles or does not know it), and never carries the reply's text.
pub(crate) async fn reply_candidates(node: &Node, is_hidden: bool) -> Result<Vec<Candidate>> {
    // Oldest first, as `replies_for` gives them.
    let replies = crate::conversations::replies_for(node)?;
    let newest = replies.len().saturating_sub(REPLIES_CONSIDERED);
    let mut candidates = vec![];
    // Each agent's label is read once a pass, however many of its replies are candidates.
    let mut labels: std::collections::HashMap<(Id, Id, String), Option<String>> =
        std::collections::HashMap::new();
    for reply in replies.into_iter().skip(newest) {
        let agent = (
            reply.org.clone(),
            reply.team.clone(),
            reply.talk_with.clone(),
        );
        let label = match (is_hidden, labels.get(&agent)) {
            (true, _) => None,
            (false, Some(known)) => known.clone(),
            (false, None) => {
                let read = crate::conversations::agent_label(
                    node,
                    &reply.org,
                    &reply.team,
                    &reply.talk_with,
                )
                .await;
                labels.insert(agent, read.clone());
                read
            }
        };
        candidates.push(Candidate {
            key: format!("reply/{}/{}/{}", reply.org, reply.team, reply.id),
            notice: Notice {
                kind: NoticeKind::Reply {
                    org: reply.org,
                    team: reply.team,
                    talk_with: reply.talk_with,
                    id: reply.id,
                    label,
                },
                badge: 0,
            },
        });
    }
    Ok(candidates)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another code says that the decision was refused, whichever codes a log holds.
    #[test]
    fn only_a_decision_cut_short_is_one_of_unknown_outcome() {
        let refused = |code: Option<RefusalCode>| DecisionState::Refused {
            message: "no".into(),
            code: code.map(|code| code.as_str().to_owned()),
        };
        let cut_short = Some(RefusalCode::EnvelopeCutShort);
        assert!(is_outcome_unknown(&refused(cut_short)));
        assert!(!is_outcome_unknown(&refused(Some(
            RefusalCode::EnvelopeExpired
        ))));
        assert!(!is_outcome_unknown(&refused(None)));
        assert!(!is_outcome_unknown(&DecisionState::Delivered));
    }
}
