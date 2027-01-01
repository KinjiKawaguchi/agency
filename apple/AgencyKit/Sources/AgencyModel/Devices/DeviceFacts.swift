import AgencyAPI
import Foundation

/// Reading the node's list of devices, as the web client does (`entities/device-key/model/enrollment.ts`).
public enum DeviceFacts {
    /// The device id this key has in `org`, when it was added there: only then does the org accept its signatures.
    public static func deviceID(in list: DeviceList, key: String, org: String) -> String? {
        list.orgs.first { $0.org == org }?.devices.first { $0.publicKey == key }?.id
    }

    /// The orgs that do not yet hold this key: a new device is added to each of them.
    public static func orgsLacking(_ list: DeviceList, key: String) -> [String] {
        list.orgs.filter { org in !org.devices.contains { $0.publicKey == key } }.map(\.org)
    }

    /// What approving a request for `key` from this device does: it adds the key to each org that lacks it and that holds this device (this
    /// device signs there as the id the node gave it); to each org where the account has no device yet, through the home node, when it offers that and this
    /// device's key is kept in hardware (this device signs as the id it has in an org that lists it); and the other orgs that lack it still wait,
    /// for a device that is in them to approve.
    public struct AddPlan: Equatable, Sendable {
        public struct Target: Equatable, Sendable {
            public let org: String
            /// This device's id in that org.
            public let signer: String

            public init(org: String, signer: String) {
                self.org = org
                self.signer = signer
            }
        }

        public init(targets: [Target], firsts: [Target] = [], waits: [String]) {
            self.targets = targets
            self.firsts = firsts
            self.waits = waits
        }

        public let targets: [Target]
        /// The orgs where the account has no device yet and the home node adds the key for this device's approval: the signer is this device's id in another org.
        public let firsts: [Target]
        /// The orgs that lack the key and that this device is not added to: it cannot add the key there.
        public let waits: [String]

        public var adds: [String] { targets.map(\.org) }
        public var addsFirst: [String] { firsts.map(\.org) }
        /// Whether this plan adds the key to the same orgs as `other`, each kind apart: an approval is for what the person was shown, not for what a later list makes of it.
        public func addsTheOrgs(of other: AddPlan) -> Bool {
            Set(adds) == Set(other.adds) && Set(addsFirst) == Set(other.addsFirst)
        }
        /// Whether approving here adds the key anywhere.
        public var canApprove: Bool { !targets.isEmpty || !firsts.isEmpty }
    }

    /// - Parameter offersFirst: this device may approve an account's first device in an org (the node offers it, and this device's key is kept in hardware).
    public static func addPlan(_ list: DeviceList, key: String, ownKey: String, offersFirst: Bool = false) -> AddPlan {
        var targets: [AddPlan.Target] = []
        var firsts: [AddPlan.Target] = []
        var waits: [String] = []
        // This device's id in the first org that lists it, looked up by its key and never derived from it. A key has one id in every org (the node writes a device under its
        // key's own id, `Device::new(public_key.device_id(), …)` in `devices.rs`, and refuses another for a first device), and a key that came from a move is promoted only once every org
        // that listed the earlier key lists it (`KeyMover`), so the id the list gives here is the one the home node takes from an org whose root key it holds.
        let ownAnywhere = list.orgs.lazy.compactMap { deviceID(in: list, key: ownKey, org: $0.org) }.first
        for org in orgsLacking(list, key: key) {
            if let signer = deviceID(in: list, key: ownKey, org: org) {
                targets.append(.init(org: org, signer: signer))
            } else if offersFirst, let signer = ownAnywhere, isWithoutDevice(list, org: org) {
                firsts.append(.init(org: org, signer: signer))
            } else {
                waits.append(org)
            }
        }
        return AddPlan(targets: targets, firsts: firsts, waits: waits)
    }

    /// Whether the account has no device at all in `org`: only then is a device's first approval the account key's to sign.
    static func isWithoutDevice(_ list: DeviceList, org: String) -> Bool {
        list.orgs.contains { $0.org == org && $0.devices.isEmpty }
    }

    /// Requests to add some other device, which this one can confirm.
    public static func requestsFromOthers(_ list: DeviceList, ownKey: String) -> [DeviceRequest] {
        list.requests.filter { $0.publicKey != ownKey }
    }

    /// One row for each device of the person, whatever the number of orgs it is in, the newest first.
    public struct Row: Equatable, Identifiable, Sendable {
        public let id: String
        public let label: String
        public let publicKey: String
        public let addedAt: Instant
        public let orgs: [String]
        public let isThisPhone: Bool
        /// The key this app had before it was moved to a new one (`KeyMover`), while the node still lists it.
        public let isEarlierKey: Bool
    }

    public static func rows(_ list: DeviceList, ownKey: String, earlierKey: String? = nil) -> [Row] {
        var order: [String] = []
        var byID: [String: (device: Device, orgs: [String])] = [:]
        for org in list.orgs {
            for device in org.devices {
                if byID[device.id] == nil { order.append(device.id) }
                byID[device.id, default: (device, [])].orgs.append(org.org)
            }
        }
        return order.compactMap { id in byID[id] }
            .map { Row(id: $0.device.id, label: $0.device.label, publicKey: $0.device.publicKey, addedAt: $0.device.addedAt, orgs: $0.orgs, isThisPhone: $0.device.publicKey == ownKey, isEarlierKey: $0.device.publicKey == earlierKey) }
            .sorted { $0.addedAt > $1.addedAt }
    }
}
