import AgencyAPI
import AgencyProtocol
import Foundation

/// What renaming one of the person's devices comes to, worked out from the node's list (as the web does, `pages/settings/model/signers/rename.ts`): in which orgs the rename is
/// signed and sent, and where it is not.
///
/// A device is one thing to the person, but each org lists it, and names it, on its own. A rename gives it a new label and changes nothing else of it. It is one
/// change for each org that lists the device and where this device is added (this device signs there as its own id), and an org where this device is not added
/// keeps the old name: the person is told.
public struct DeviceRenamePlan: Equatable, Sendable {
    /// One change to sign and send.
    public struct Target: Equatable, Sendable {
        public let org: String
        /// The id of the device to rename in this org, as the node gave it: it is signed as it is.
        public let deviceID: String
        /// This device's own id in the org, which signs the change.
        public let signer: String
    }

    /// Why a name cannot be sent.
    public enum Problem: Equatable, Sendable {
        case empty
        /// More than `DeviceChange.maxLabelLength` characters, counted as the node counts them.
        case long
    }

    /// One name some orgs give the device, with those orgs.
    public struct Naming: Equatable, Sendable {
        public let label: String
        public let orgs: [String]
    }

    /// The name as the person typed it, without the spaces around it.
    public let label: String
    public let problem: Problem?
    /// Every org that lists the device, in the node's order; none when it was removed.
    public let listedIn: [String]
    /// The orgs that list the device and give it a name other than `label`, where this device is added: the rename is sent to each.
    public let targets: [Target]
    /// The orgs that list the device and give it a name other than `label`, where this device is not added, so that it cannot sign.
    public let stillIn: [String]
    /// Whether this device is added in any org that lists the device: with none, no name can be signed.
    public let canSign: Bool
    /// The names the orgs give the device when they do not all give the same one; none when they agree.
    public let apart: [Naming]

    /// - Parameter typed: what the person typed; the name is it, trimmed. With none, the plan says only where this device can sign and what the orgs call the device now.
    public init(for key: String, in list: DeviceList, ownKey: String, typed: String = "") {
        let name = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        label = name
        problem = Self.problem(of: name)
        let listing = list.orgs.compactMap { org in org.devices.first { $0.publicKey == key }.map { (org: org.org, device: $0) } }
        let signers = listing.map { (entry: $0, signer: DeviceFacts.deviceID(in: list, key: ownKey, org: $0.org)) }
        listedIn = listing.map(\.org)
        canSign = signers.contains { $0.signer != nil }
        let changing = signers.filter { $0.entry.device.label != name }
        targets = changing.compactMap { one in one.signer.map { Target(org: one.entry.org, deviceID: one.entry.device.id, signer: $0) } }
        stillIn = changing.filter { $0.signer == nil }.map(\.entry.org)
        let labels = listing.map(\.device.label).reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }
        apart = labels.count < 2 ? [] : labels.map { shown in Naming(label: shown, orgs: listing.filter { $0.device.label == shown }.map(\.org)) }
    }

    /// Whether no org lists the device any more: it was removed meanwhile.
    public var isGone: Bool { listedIn.isEmpty }

    /// Whether there is something to send: a name that can be sent, and an org that does not give it yet where this device can sign.
    public var canSave: Bool { problem == nil && !targets.isEmpty }

    private static func problem(of label: String) -> Problem? {
        if label.isEmpty { return .empty }
        return label.unicodeScalars.count > DeviceChange.maxLabelLength ? .long : nil
    }
}
