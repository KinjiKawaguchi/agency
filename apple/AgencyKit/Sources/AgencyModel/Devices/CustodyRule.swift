import AgencyAPI
import AgencyProtocol
import Foundation

/// What the approving app signs of where the new device's key is kept. The custody is the approver's word (`docs/protocol.md`, "Key custody"):
/// the node holds the add for the root's presence unless the approver's own key is kept at least as well, and nothing else checks the claim.
public enum CustodyRule {
    /// The custody to sign into the add: what the device asked for, or less when the approver lowers it. Never more: a request that said
    /// `browser` is not signed as `hardware`, and one that said nothing is not signed with a custody at all.
    /// - Returns: `nil` to sign none; the node counts that as a file.
    /// - Throws: `DeviceChangeSenderError.unknownCustody` for a word this app does not know, asked for or chosen.
    public static func toSign(requested: Custody?, lowered: Custody? = nil) throws -> Custody? {
        guard requested != .unknown, lowered != .unknown else { throw DeviceChangeSenderError.unknownCustody }
        guard let requested else { return nil }
        guard let lowered else { return requested }
        // Both are known here, so both have a rank.
        return (lowered.rank ?? 0) < (requested.rank ?? 0) ? lowered : requested
    }
}

extension DeviceRequest {
    /// What the approver is told of where the asking device says its key is kept, as that device's word and not a fact, beside the pairing code.
    public var custodyClaim: String { Ja.Devices.custodyClaim(custody) }

    /// How the request reached the node, said beside the pairing code: a request made directly on the node's machine is the one an agent there can
    /// make, so it is said plainly.
    public var viaWords: String { Ja.Devices.via(via) }
}
