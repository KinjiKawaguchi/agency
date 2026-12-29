//! The owner's device approves a draft of the org's next version (docs/protocol.md, "An approval from the owner's
//! device"). The owner changes the org in an app as a draft, the whole next version of the definition; this node words
//! the difference from the newest version and says the custody it needs (`terms`), one of the owner's devices signs an
//! approval of that draft and those words (`agency_proto::root_approval`), and this node signs the draft with the root
//! key once it took the approval (`approve`). The root key stays on this node.
//!
//! The node decides, under the lock of the org's versions and the write lock, at the moment it signs:
//! - the owner turned approvals on for the org at this node's terminal (`agency root-approvals`), and the root key signs
//!   without asking for presence (as for a held change, `held_approvals`);
//! - the draft is the next version after the newest, of this org, with no recovery waiting, changes something, and is no
//!   change a device never approves (the root's account or keys);
//! - the approval names this org, root, account and newest version, the digest of the draft sent and of this node's
//!   words for it, is by a listed, unrevoked device of the root's account whose custody is at least what the draft needs
//!   (`approval_custody_needed`), is in its time, and its `once` was not spent.
//!
//! The approval is spent, by its `once` and never by its signature, once the version is signed and before it is
//! published, under the same locks (`draft-approvals.json`). It binds the newest version too, so once the version is out
//! no copy of it matches the newest again: either alone keeps it to one version. The version signed is the draft, byte
//! for byte: anything signing would change in it refuses the approval and publishes nothing.
use crate::error::{Error, ErrorKind, Result};
use crate::held_approvals::{check_rank, signable_org, MOST_APPROVALS_PER_MINUTE};
use crate::node::Node;
use agency_proto::clock;
use agency_proto::org::{Custody, SignedOrg};
use agency_proto::org_units::check_shape_change;
use agency_proto::root_approval::{
    approval_custody_needed, check_root_approval, draft_digest, draft_words, words_digest,
    DraftApproval, DraftApprovalTerms, DraftApproved, DraftBase, HeldDraft, APPROVAL_SKEW_SECONDS,
};
use agency_proto::{Id, OrgDefinition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The journal's event of the approvals of drafts the node refuses or signs on.
pub const EVENT: &str = "draft-approval";

/// An approval of a draft this node spent, under its `once` in `draft-approvals.json`: kept until it could no longer be
/// taken for its time (`ends`, with a margin of the clocks' skew).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpentDraftApproval {
    pub org: Id,
    pub device: Id,
    pub version: u64,
    pub ends: String,
}

/// A draft as this node weighs it against the newest version.
struct Weighed {
    draft: String,
    words: Vec<String>,
    custody: Custody,
}

/// What a client makes a draft of `org` from: the newest version as it was signed. Refused where no draft would be taken
/// for the org's settings (approvals off, no root key here, a root key that asks for presence), before anyone edits one.
pub fn base(node: &Node, org: &Id) -> Result<DraftBase> {
    let current = signable_org(node, org)?;
    Ok(DraftBase {
        digest: current.digest(),
        definition: current.body,
    })
}

/// What a client reads before a device approves `draft` as the next version of `org`.
pub fn terms(node: &Node, org: &Id, draft: &OrgDefinition) -> Result<DraftApprovalTerms> {
    let current = signable_org(node, org)?;
    let weighed = weigh(node, &current, draft)?;
    Ok(DraftApprovalTerms {
        org: org.clone(),
        root: current.body.root.public_key.clone(),
        account: current.body.root.account.clone(),
        after: current.body.version,
        after_digest: current.digest(),
        draft: weighed.draft,
        words: weighed.words,
        custody: weighed.custody,
    })
}

/// Takes an approval of a draft of `org` and signs the draft on it, as the next version. A refusal is written to the
/// journal with its reason and the approving device's id, never with its bytes.
pub async fn approve(node: &Node, org: &Id, input: &DraftApproval) -> Result<DraftApproved> {
    let device = &input.approval.signer;
    if !node.take_approval(org, MOST_APPROVALS_PER_MINUTE) {
        let error = Error::new(
            ErrorKind::TooMany,
            "too many approvals for this org in the last minute; try again in a minute",
        );
        note_refused(node, org, device, &error);
        return Err(error);
    }
    let answer = approve_draft(node, org, input).await;
    if let Err(error) = &answer {
        note_refused(node, org, device, error);
    }
    answer
}

async fn approve_draft(node: &Node, org: &Id, input: &DraftApproval) -> Result<DraftApproved> {
    let versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let current = signable_org(node, org)?;
    let weighed = weigh(node, &current, &input.draft)?;
    let approval = &input.approval.body;
    let mut spent = live_spent(node)?;
    if spent.contains_key(&approval.once) {
        return Err(Error::new(
            ErrorKind::Conflict,
            "this approval was used already",
        ));
    }
    let words = words_digest(&weighed.words);
    let held = HeldDraft {
        draft: &weighed.draft,
        words: &words,
    };
    let device = check_root_approval(&current, held, &input.approval, node.now())
        .map_err(|why| Error::new(ErrorKind::Unauthorized, why))?;
    check_rank(device.custody(), weighed.custody)?;
    let device = device.id.clone();
    let doc = crate::orgs::amend_with_held(
        node,
        org,
        &versions,
        // `weigh` took the draft as the next version after the newest, under the same locks `amend_with_held` reads it in.
        |body| {
            *body = input.draft.clone();
            Ok(())
        },
        |doc| {
            // The version is the draft the device approved, byte for byte. `weigh` refuses what signing would change in a
            // body (a recovery in either version, a delegation's reach naming what the draft removes), so no draft that
            // gets here differs; this holds the promise should signing come to change more.
            if draft_digest(&doc.body).as_ref() != Some(&weighed.draft) {
                return Err(Error::new(
                    ErrorKind::Conflict,
                    "signing would change the draft the device approved, so nothing was signed: draft it again",
                ));
            }
            spent.insert(
                approval.once.clone(),
                SpentDraftApproval {
                    org: org.clone(),
                    device: device.clone(),
                    version: doc.body.version,
                    ends: approval.ends.as_str().to_owned(),
                },
            );
            node.store().save_draft_approvals(&spent)
        },
    )?;
    node.journal().info(
        EVENT,
        &format!(
            "signed a draft of {org} as version {} on the approval of device {device}",
            doc.body.version
        ),
    );
    Ok(DraftApproved {
        org: org.clone(),
        version: doc.body.version,
    })
}

/// Weighs `draft` against `current`, the newest version: its digest, this node's words for the difference, and the least
/// custody that may approve it.
fn weigh(node: &Node, current: &SignedOrg, draft: &OrgDefinition) -> Result<Weighed> {
    if draft.org != current.body.org {
        return Err(Error::bad_request("the draft is of another org"));
    }
    if draft.version != current.body.version + 1
        || draft.prev.as_deref() != Some(current.digest().as_str())
    {
        return Err(another_version());
    }
    if current.body.root.pending.is_some() {
        return Err(Error::new(
            ErrorKind::Conflict,
            "a recovery of the root waits, and the next version the root signs ends it: sign at the root's node",
        ));
    }
    check_draft_time(node, current, draft)?;
    // What signing would refuse is refused here, by the same functions, before a device approves it.
    crate::orgs::refuse_next_version(node, &current.body, draft)?;
    crate::orgs::refuse_to_sign(node, draft)?;
    check_shape_change(&current.body, draft).map_err(Error::bad_request)?;
    let words = draft_words(&current.body, draft);
    if words.is_empty() {
        return Err(Error::bad_request("the draft changes nothing"));
    }
    let past = crate::org_past::past_for(node, current, draft)?;
    let custody = approval_custody_needed(&current.body, draft, &past)
        .map_err(|why| Error::new(ErrorKind::Forbidden, why.to_string()))?;
    let draft =
        draft_digest(draft).ok_or_else(|| Error::bad_request("the draft cannot be read"))?;
    Ok(Weighed {
        draft,
        words,
        custody,
    })
}

/// A draft's `at` is when it was made: no earlier than the newest version's, and no further ahead of this node's clock
/// than an approval may be.
fn check_draft_time(node: &Node, current: &SignedOrg, draft: &OrgDefinition) -> Result<()> {
    let Some(at) = clock::parse(&draft.at) else {
        return Err(Error::bad_request("the draft's time does not read"));
    };
    if (at - node.now()).whole_seconds() > APPROVAL_SKEW_SECONDS {
        return Err(Error::bad_request(
            "the draft is made ahead of the node's clock",
        ));
    }
    if clock::parse(&current.body.at).is_some_and(|newest| at < newest) {
        return Err(Error::bad_request(
            "the draft is made before the newest version",
        ));
    }
    Ok(())
}

fn another_version() -> Error {
    Error::new(
        ErrorKind::Conflict,
        "the draft does not follow the newest version: another version was signed since, so draft it again",
    )
}

/// The approvals spent that could still be taken for their time (an approval has ended once its `ends` is past on this
/// node's clock, `check_root_approval`); the others are dropped when the file is next written.
fn live_spent(node: &Node) -> Result<BTreeMap<String, SpentDraftApproval>> {
    let now = node.now();
    let mut spent = node.store().draft_approvals()?;
    spent.retain(|_, one| {
        clock::parse(&one.ends)
            .is_none_or(|ends| (now - ends).whole_seconds() <= APPROVAL_SKEW_SECONDS)
    });
    Ok(spent)
}

/// Writes a refused approval: the org, the device it names and the reason, never its bytes.
fn note_refused(node: &Node, org: &Id, device: &Id, error: &Error) {
    node.journal().warn(
        EVENT,
        &format!(
            "refused an approval of a draft of {org} from device {device}: {}",
            error.message
        ),
    );
}
