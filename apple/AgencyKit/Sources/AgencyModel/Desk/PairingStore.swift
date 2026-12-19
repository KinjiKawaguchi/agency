import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// What the pairing needs from the node. `NodeClient` is the real one.
public protocol PairingClient: Sendable {
    func devices() async throws -> DeviceList
    /// What the node says of itself, for the capability `deviceCustody`.
    func about() async throws -> About
    func requestDevice(label: String, publicKey: String, custody: Custody?) async throws -> DeviceRequest
}

extension NodeClient: PairingClient {}

/// How a device that asked to be added gets approved: from one of the person's devices when they have
/// one, and otherwise at the node's machine, because only the account key can add a first device.
public enum ApprovalWay: Equatable, Sendable {
    /// Open Agency on one of these devices (their labels) and approve it under Devices.
    case fromDevices(labels: [String])
    /// The account has no device yet: run this command on the machine the node runs on.
    case atTheNode(command: String)
}

/// Whether this phone's key is one of the person's devices, and how to get it added.
///
/// A key signs decisions only once it is added to the org. The phone asks to be added; the node keeps
/// the request and shows a pairing code; the person compares that code on a device that is already
/// added (or at the node's terminal) and adds this one. Until then the desk can be read, not answered.
@MainActor
@Observable
public final class PairingStore {
    /// What the node's machine is told when it has no device yet and the node says nothing more exact.
    public static let defaultCommand = "agency device-add"

    public enum Status: Equatable, Sendable {
        case checking
        /// The key is a device in these orgs.
        case ready(orgs: [String])
        case notRequested
        /// Asked, and not added yet: the code to compare, and how to approve it.
        case waiting(code: String, approval: ApprovalWay)
        case failed(String)
    }

    /// The orgs of the account that do not hold this phone's key while others do (agency#2733): what is missing, whether the node already
    /// keeps a request for it, and where it gets approved.
    public struct Lacking: Equatable, Sendable {
        public let orgs: [String]
        public let isAsked: Bool
        public let approval: ApprovalWay

        public init(orgs: [String], isAsked: Bool, approval: ApprovalWay) {
            self.orgs = orgs
            self.isAsked = isAsked
            self.approval = approval
        }
    }

    public private(set) var status: Status = .checking
    public private(set) var isAsking = false
    /// This phone was added while the screen waited for it: the inbox says so once, and the screen lets it go (`noteAddedSeen`) after a while or when a request is opened. A phone that
    /// is found added when the app opens was not waiting, and is not said to have just been added.
    public private(set) var isJustAdded = false
    /// Set only while `status` is `ready` and some org of the account lacks this key.
    public private(set) var lacking: Lacking?

    @ObservationIgnored private let client: any PairingClient
    @ObservationIgnored private let key: DevicePublicKey
    @ObservationIgnored private let label: String
    @ObservationIgnored private let custody: DeviceKeyCustody
    @ObservationIgnored private let attempts: Int
    /// Which read is the newest, so that an older one that ends later does not put its answer over a newer.
    @ObservationIgnored private var generation = 0
    @ObservationIgnored private let pause: @Sendable () async -> Void

    /// - Parameters:
    ///   - key: this phone's public key.
    ///   - label: what the other devices show for this one, such as `iPhone` (never the name the owner gave the phone).
    ///   - custody: where the key is kept, as its signer says it, which the request says when the node takes it and the claim is of this key. The
    ///     app's own keys are made only in the Secure Enclave, so the apps say `hardware`, and only a claim made from the enclave's key can.
    ///   - attempts: how many times a read that fails is tried before it is reported.
    ///   - pause: waits between two tries, without holding the thread it runs on.
    public init(
        client: any PairingClient, key: DevicePublicKey, label: String, custody: DeviceKeyCustody, attempts: Int = 3,
        pause: @escaping @Sendable () async -> Void = { try? await Task.sleep(for: .seconds(1)) }
    ) {
        self.client = client
        self.key = key
        self.label = label
        self.custody = custody
        self.attempts = max(1, attempts)
        self.pause = pause
    }

    /// This phone's code, which the node computes the same way from the key.
    public var pairingCode: String { key.fingerprint.pairingCode }

    public var isReady: Bool {
        if case .ready = status { true } else { false }
    }

    /// Whether the node has said what this phone is to it: added, asked, or neither. A read that failed says nothing, so it is not an answer.
    public var hasAnswer: Bool {
        switch status {
        case .ready, .waiting, .notRequested: true
        case .checking, .failed: false
        }
    }

    /// Reads the devices again. **Only the newest read counts**: an older one that ends after a newer one (the read on appearance and the one of the
    /// loop overlap) is let go, so that "not added" is never put back over "added". A read that fails is tried again a few times, and it never takes
    /// back what the node last said, except for a refusal that will not mend, which is shown: a phone that was added stays added when the connection
    /// is not up yet or the sign-in is being renewed. The failure is shown only while there is no answer.
    public func refresh() async {
        generation += 1
        let mine = generation
        var failure: (any Error)?
        for attempt in 0..<attempts {
            if attempt > 0 { await pause() }
            do {
                let list = try await client.devices()
                guard mine == generation else { return }
                apply(list)
                return
            } catch where DeskStore.isCancelled(error) {
                // The reload (or the screen going away) replaced this read: it says nothing about the node, so nothing changes and it is not asked again.
                return
            } catch {
                failure = error
                if !Self.mayMend(error) { break }
            }
        }
        guard mine == generation, let failure else { return }
        if Self.isRefusal(failure) || !hasAnswer { status = .failed(DeskStore.reason(failure)) }
    }

    /// Whether asking again may change the answer: not for a sign-in that is over, nor for a refusal. A status that says the request was not judged, and a
    /// connection that did not get through, may.
    private static func mayMend(_ error: any Error) -> Bool {
        switch error {
        case NodeError.notSignedIn, NodeError.sessionExpired: false
        default: !isRefusal(error)
        }
    }

    /// The node answered, and the answer is no: any status that is not one that says the request was not judged (`NodeError.isBusy`).
    private static func isRefusal(_ error: any Error) -> Bool {
        if case NodeError.http(let status, _) = error { return !NodeError.isBusy(status: status) }
        return false
    }

    /// The words that said the phone was added have been seen, or have stood long enough.
    public func noteAddedSeen() { isJustAdded = false }

    private func apply(_ list: DeviceList) {
        let mine = key.string
        let orgs = list.orgs.filter { $0.devices.contains { $0.publicKey == mine } }.map(\.org)
        lacking = nil
        if !orgs.isEmpty {
            if case .waiting = status { isJustAdded = true }
            status = .ready(orgs: orgs)
            let missing = DeviceFacts.orgsLacking(list, key: mine)
            if !missing.isEmpty {
                lacking = Lacking(orgs: missing, isAsked: list.requests.contains { $0.publicKey == mine }, approval: Self.approval(in: list, among: missing))
            }
        } else if let request = list.requests.first(where: { $0.publicKey == mine }) {
            status = .waiting(code: request.pairingCode, approval: Self.approval(in: list))
        } else {
            status = .notRequested
        }
    }

    /// The person's devices, whatever the number of orgs each is in, oldest first: the places to approve from.
    static func approval(in list: DeviceList) -> ApprovalWay { approval(in: list, among: list.orgs.map(\.org)) }

    /// How a request that waits only for the orgs in `orgs` gets approved: from the devices that are added in them, or at the node when none is.
    static func approval(in list: DeviceList, among orgs: [String]) -> ApprovalWay {
        var seen = Set<String>()
        let devices = list.orgs.filter { orgs.contains($0.org) }.flatMap(\.devices).sorted { $0.addedAt < $1.addedAt }.filter { seen.insert($0.id).inserted }
        return devices.isEmpty ? .atTheNode(command: command(in: list)) : .fromDevices(labels: devices.map(\.label))
    }

    /// The command the node gave for its machine, or the default. A value that is empty, over 500
    /// characters or holds a control character is not shown: it is only ever displayed, never run, and
    /// it must not be able to hide anything on a screen.
    static func command(in list: DeviceList) -> String {
        guard let command = list.node?.command?.trimmingCharacters(in: .whitespacesAndNewlines), !command.isEmpty,
              command.unicodeScalars.count <= 500,
              !command.unicodeScalars.contains(where: { $0.properties.generalCategory == .control })
        else { return defaultCommand }
        return command
    }

    /// Asks the node to add this phone: in every org when it is in none, and in the orgs that lack it when it is in others.
    public func requestAdd() async {
        guard !isAsking else { return }
        isAsking = true
        defer { isAsking = false }
        do {
            let request = try await client.requestDevice(label: label, publicKey: key.string, custody: try await statedCustody())
            // The list says how it gets approved; without it, the node's machine is the way that always works.
            let list = try? await client.devices()
            generation += 1
            if isReady {
                // Already a device of some orgs: it stays one. The request is for the orgs that lack it.
                if let list { apply(list) } else if let current = lacking { lacking = Lacking(orgs: current.orgs, isAsked: true, approval: current.approval) }
                return
            }
            status = .waiting(code: request.pairingCode, approval: list.map(Self.approval(in:)) ?? .atTheNode(command: Self.defaultCommand))
        } catch where DeskStore.isCancelled(error) {
            // The screen went away while the request was sent: what the node says is read again when it is back.
            return
        } catch {
            generation += 1
            status = .failed(DeskStore.reason(error))
        }
    }

    /// The custody the request says: this key's, when the node lists `deviceCustody` (an older node refuses a request with a field it does not
    /// know), none when it does not, and none for a claim that is of another key than this one. A node that cannot say now is not taken for one that
    /// lacks it: the request fails and is asked again, so that a phone is never added with its custody left out by chance.
    private func statedCustody() async throws -> Custody? {
        guard custody.covers(key) else { return nil }
        do {
            return try await client.about().has(.deviceCustody) ? custody.word : nil
        } catch NodeError.http(404, _) {
            return nil
        }
    }
}
