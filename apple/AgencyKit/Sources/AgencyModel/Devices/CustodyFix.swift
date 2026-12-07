import AgencyAPI
import Foundation

/// What the way to fix a key the team does not take comes to, worked out from the node's list of devices: the person's other devices whose key is kept in hardware, which
/// are the ones that can add this one again, and the orgs this device would come back to through each. A key this team does not take is one the node counts as kept in a
/// file (a device added before the node recorded where a key is kept): the fix is to remove this device and add it again from a device the team does take.
public struct CustodyFix: Equatable, Sendable {
    /// Another device of the person whose key is kept in hardware, and the orgs that list it.
    public struct Other: Equatable, Identifiable, Sendable {
        public let id: String
        public let label: String
        public let orgs: [String]
    }

    /// This device, as the devices list has it.
    public let thisDevice: DeviceFacts.Row
    /// The other devices of the person that keep their key in hardware, in the order the node lists them.
    public let others: [Other]

    /// - Returns: `nil` when the list does not hold this device, which has nothing to fix there.
    public init?(_ list: DeviceList, ownKey: String) {
        guard let row = DeviceFacts.rows(list, ownKey: ownKey).first(where: \.isThisPhone) else { return nil }
        thisDevice = row
        var order: [String] = []
        var found: [String: (label: String, orgs: [String])] = [:]
        for org in list.orgs {
            for device in org.devices where device.custody == .hardware && device.publicKey != ownKey {
                if found[device.id] == nil { order.append(device.id) }
                found[device.id, default: (device.label, [])].orgs.append(org.org)
            }
        }
        others = order.compactMap { id in found[id].map { Other(id: id, label: $0.label, orgs: $0.orgs) } }
    }

    /// The orgs of this device that `other` is not in: it cannot add this device again there, so it is not back there until a device that is in them adds it.
    public func leftOut(by other: Other) -> [String] {
        thisDevice.orgs.filter { !other.orgs.contains($0) }
    }

    /// The orgs of this device that `other` is in: where it comes back.
    public func returnsTo(by other: Other) -> [String] {
        thisDevice.orgs.filter { other.orgs.contains($0) }
    }

    /// Whether any other device keeps its key in hardware: without one, removing this device would leave nothing that can add it again.
    public var hasOther: Bool { !others.isEmpty }
}
