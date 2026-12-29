import AgencyAPI
import AgencyProtocol

/// Who may approve a held change, as far as its kind says (the root's node's table, `rank_needed`, in docs/protocol.md "An approval of a held change"). The node's terms say what a
/// change needs before anything is signed, and the node decides again when the approval comes: this only keeps the app from offering what would be refused.
public enum HeldApprovalRules {
    /// The least custody of a device that may approve `change`; `nil` for a kind no device approves or this app does not know. A removal or a rename needs at least the custody of
    /// the device it touches, which only the root's node reads.
    public static func leastCustody(for change: RootChangeRef) -> Custody? {
        guard let kind = change.kind.flatMap(HeldChange.Kind.init(rawValue:)) else { return nil }
        switch kind {
        case .addMember, .claimSeat, .addDevice: return .hardware
        case .setTalkCustody:
            // A list that is missing is read as the widest, as the node reads it.
            guard let custody = change.custody else { return .hardware }
            return custody.contains(Custody.browser.rawValue) ? .hardware : .browser
        case .removeDevice, .renameDevice, .setAim, .clearAim, .setTarget, .clearTarget, .setUnitBudget, .clearUnitBudget: return .browser
        }
    }

    /// Whether a device kept in `own` may approve what needs `needed`. A key in a file never approves, and neither does one whose custody is not known.
    public static func canApprove(with own: Custody?, needing needed: Custody) -> Bool {
        guard let own, own != .file, let ownRank = own.rank, let neededRank = needed.rank else { return false }
        return ownRank >= neededRank
    }
}
