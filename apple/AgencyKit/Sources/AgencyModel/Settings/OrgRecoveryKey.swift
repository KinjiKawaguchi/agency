import AgencyAPI
import Foundation

/// What the node says of one org's recovery key, with the command that makes it or replaces it.
public struct OrgRecoveryKey: Equatable, Sendable, Identifiable {
    public let org: String
    public let orgLabel: String
    public let state: RecoveryKeyState.State
    /// When the version that set the current key was signed, when the node said.
    public let madeAt: Date?

    public var id: String { org }

    public init(org: String, orgLabel: String, state: RecoveryKeyState.State, madeAt: Date? = nil) {
        self.org = org
        self.orgLabel = orgLabel
        self.state = state
        self.madeAt = madeAt
    }

    /// The orgs whose root key the node holds, in the node's order: only the org's root node can say, and only to its owner, so any other org is not listed. An org the node did not
    /// say for (no `recoveryKey`) is `notKnown`, never "not made".
    public static func of(_ orgs: [OrgRef]) -> [OrgRecoveryKey] {
        orgs.filter(\.isRoot).map { org in
            OrgRecoveryKey(org: org.id, orgLabel: org.label, state: org.recoveryKey?.state ?? .notKnown, madeAt: org.recoveryKey?.madeAt?.date)
        }
    }

    /// The command that makes the key, or replaces one that is there. An id the node would not have made is never put into a command to paste: the command then has no org.
    public var command: String {
        guard Self.isId(org) else { return "agency root-recovery" }
        return "agency root-recovery --org \(org)" + (state == .made ? " --replace" : "")
    }

    /// The node's rule for an id: lowercase letters, digits and hyphens, not starting with a hyphen, at most 40 characters.
    static func isId(_ value: String) -> Bool {
        guard (1...40).contains(value.count), value.first != "-" else { return false }
        return value.unicodeScalars.allSatisfy { ($0.value >= 0x61 && $0.value <= 0x7A) || ($0.value >= 0x30 && $0.value <= 0x39) || $0 == "-" }
    }

    /// The one state a row says for several orgs: the worst first, since a missing key is what the owner has to act on, then one the node did not answer for, then a key that is there.
    public static func worst(of keys: [OrgRecoveryKey]) -> RecoveryKeyState.State? {
        [.notMade, .notKnown, .made].first { state in keys.contains { $0.state == state } }
    }
}
