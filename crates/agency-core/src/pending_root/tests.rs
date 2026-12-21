use super::*;
use crate::owner_changes::OwnerChange;

/// A held change of acme under `handle`.
fn held(handle: &str) -> PendingRootChange {
    let budget = OwnerChange::SetUnitBudget {
        by: Id::parse("alice").unwrap(),
        unit: Id::parse("app").unwrap(),
        weekly_budget_usd: 500,
    };
    PendingRootChange {
        id: handle.into(),
        org: Id::parse("acme").unwrap(),
        received_at: "2026-12-21T00:00:00Z".into(),
        order: 1,
        change: RootChange::Owner(budget),
        signed_version: None,
        signing: None,
        approvals: vec![],
    }
}

/// docs/protocol.md, the `root` notice: its id is 16 hex digits of SHA-256(`agency/push-id/v1` followed by the
/// handle), never the handle. The digits are worked out apart from the code.
#[test]
fn a_held_change_is_named_in_a_notice_by_its_push_id_never_by_its_handle() {
    assert_eq!(notice_id_of("h-0123"), "86dde98cf540b29e");
    assert_eq!(held("h-0123").notice_id(), "86dde98cf540b29e");
    assert_ne!(held("h-0124").notice_id(), held("h-0123").notice_id());
}
