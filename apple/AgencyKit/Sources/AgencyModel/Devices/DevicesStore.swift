import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Where the devices screen reads from. `NodeClient` is the real one.
public protocol DevicesSource: Sendable {
    func devices() async throws -> DeviceList
    /// What the node says of itself, for the capability `firstDeviceApproval`.
    func about() async throws -> About
    /// The changes the root's node holds for its owner to sign (`Me.rootChanges`), so that a request this device approved is still
    /// known to be held after the screen is opened again.
    func heldChanges() async throws -> [RootChangeRef]
}

extension NodeClient: DevicesSource {
    public func heldChanges() async throws -> [RootChangeRef] { try await me().rootChanges }
}

/// Adds another device when the person has compared the codes.
public protocol DeviceAdder: Sendable {
    func add(_ request: DeviceRequest) async throws -> [DeviceChangeResult]
}

extension DeviceChangeSender: DeviceAdder {}

/// Approves a device for the orgs the screen showed, and for no other.
public protocol DeviceApprover: Sendable {
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult]
}

extension DeviceChangeSender: DeviceApprover {
    public func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] {
        try await approve(request, shown: shown, lowering: nil)
    }
}

/// The devices screen: the person's devices, the devices waiting to be added, and confirming one.
@MainActor
@Observable
public final class DevicesStore {
    /// How often the open screen asks the node again for its devices and their requests.
    public static let pollSeconds = 4

    public private(set) var rows: [DeviceFacts.Row] = []
    /// This phone's id in the node's list of devices, once the list has been read and holds it: what a push registration names.
    public var thisDeviceID: String? { rows.first { $0.isThisPhone }?.id }
    /// Requests to add some other device, which this one can confirm.
    public private(set) var requests: [DeviceRequest] = []
    /// What approving each request does from this device, by the request's key, as of the last read.
    public private(set) var plans: [String: DeviceFacts.AddPlan] = [:]
    public private(set) var isLoaded = false
    public private(set) var loadFailure: String?
    /// The list could not be read and none was read before it: there is nothing to count.
    public var isUnreadable: Bool { !isLoaded && loadFailure != nil }
    /// Requests being confirmed, by key.
    public private(set) var confirming: Set<String> = []
    /// What was said for a confirmed request, by key, until the request leaves the list.
    public private(set) var confirmed: [String: String] = [:]
    /// What was said, by key, for a request this device approved just now that is neither added nor refused (the root's node holds it
    /// for its owner), until the request leaves the list.
    public private(set) var heldHere: [String: String] = [:]
    /// The ids of the devices the node says it holds an add of for the root key's owner (`Me.rootChanges`), as of the last read.
    private var heldAtNode: Set<String> = []
    public private(set) var confirmFailures: [String: String] = [:]

    /// The devices being removed, by row id. One removal at a time for each.
    public private(set) var removing: Set<String> = []
    /// What was said of a removal the root's node holds for its owner, or that the node explained, by row id, until the device leaves the list:
    /// it is neither removed nor refused, and is not asked for again.
    public private(set) var removalNotes: [String: String] = [:]
    public private(set) var removalFailures: [String: String] = [:]
    /// What was said of the last removal that took effect. The device has left the list by then, so it has no row to say it on.
    public private(set) var removedNotice: String?
    /// The devices being renamed, by row id. One rename at a time for each.
    public internal(set) var renaming: Set<String> = []
    /// What was said of the last rename of each device, by row id, one line each: where it waits for the root key's node (with the command), where it failed, where this
    /// app cannot sign, and which orgs still give the old name. It stays until the device is renamed again or leaves the list.
    public internal(set) var renameNotes: [String: [String]] = [:]
    public internal(set) var renameFailures: [String: String] = [:]
    /// What was said of the last rename that took effect in some org or in all, until it is dismissed.
    public internal(set) var renamedNotice: String?
    /// This device's own removal took effect (it is not held by the root's node): its key can never sign again, and the shell makes a new one.
    public private(set) var didRemoveThisDevice = false

    @ObservationIgnored private let source: any DevicesSource
    @ObservationIgnored private let adder: any DeviceApprover
    @ObservationIgnored let ownKey: String
    /// Whether this device's key is kept in hardware, which a first device's approval needs (the node refuses any other).
    @ObservationIgnored private let isKeyInHardware: Bool
    /// Whether the node lists `firstDeviceApproval`, as of the last read that could say.
    @ObservationIgnored private var offersFirst: Bool?
    /// The key this app had before it was moved to a new one, while its handle is kept: the row that lists it is named.
    @ObservationIgnored private let earlierKey: String?
    /// Deletes the handle of that earlier key from this phone. Called only once a removal of the earlier row is taken and a fresh list holds the key in no org.
    @ObservationIgnored private let forgetEarlierKey: (@MainActor () throws -> Void)?
    @ObservationIgnored private let remover: (any DeviceRemover)?
    @ObservationIgnored let renamer: (any DeviceRenamer)?
    /// Whether the node lists `deviceRename`, as of the last read that could say.
    @ObservationIgnored private(set) var nodeTakesRename = false
    @ObservationIgnored private let keptDecisions: @MainActor (_ deviceID: String) -> KeptDecisions
    /// The node's list as last read, which a removal is worked out from.
    @ObservationIgnored private(set) var list: DeviceList?
    /// Which read is the newest, so that an older one that ends later does not put its answer over a newer.
    @ObservationIgnored private var generation = 0

    /// A store with nothing to read and nothing to add: for a phone that has no key.
    public static var empty: DevicesStore {
        DevicesStore(source: NoDevices(), adder: NoDevices(), ownKey: nil)
    }

    private init(source: any DevicesSource, adder: any DeviceApprover, ownKey: DevicePublicKey?) {
        self.source = source
        self.adder = adder
        self.ownKey = ownKey?.string ?? ""
        isKeyInHardware = false
        remover = nil
        renamer = nil
        earlierKey = nil
        forgetEarlierKey = nil
        keptDecisions = { _ in .noneKept }
    }

    /// - Parameters:
    ///   - forgetEarlierKey: deletes the earlier key's handle from this phone; it is called once the earlier row's removal is taken (see `forgetEarlierKeyIfGone`).
    ///   - remover: removes a device of the person's; `nil` where this build has no way to (the removal is then not offered).
    ///   - renamer: renames a device of the person's; `nil` where this build has no way to (the rename is then not offered). It is offered only toward a node that lists `deviceRename`.
    ///   - keptDecisions: what is known of the decisions signed by the device with this id that are kept on this phone, waiting to be sent
    ///     (this device, or an earlier key of it that was made again), or that cannot be read now. A device is not removed while any are,
    ///     since removing its key would make each of them fail for good.
    public init(
        source: any DevicesSource, adder: any DeviceApprover, ownKey: DevicePublicKey, isKeyInHardware: Bool = false, earlierKey: DevicePublicKey? = nil, forgetEarlierKey: (@MainActor () throws -> Void)? = nil,
        remover: (any DeviceRemover)? = nil, renamer: (any DeviceRenamer)? = nil, keptDecisions: @escaping @MainActor (_ deviceID: String) -> KeptDecisions = { _ in .noneKept }
    ) {
        self.isKeyInHardware = isKeyInHardware
        self.keptDecisions = keptDecisions
        self.source = source
        self.adder = adder
        self.ownKey = ownKey.string
        self.earlierKey = earlierKey?.string
        self.forgetEarlierKey = forgetEarlierKey
        self.remover = remover
        self.renamer = renamer
    }

    /// Reads the devices again. **Only the newest read counts**: the screen's poll, a pull to refresh and the reads after an add or a removal overlap, and an older one
    /// that ends after a newer one is let go, so that a removed device does not come back, and a request that arrived since does not lose what this phone confirmed for it
    /// (the older list is what `confirmed` and `heldHere` would be filtered by). It is checked after each wait, because each one is a place another read can end first.
    public func refresh() async {
        generation += 1
        let mine = generation
        do {
            let list = try await source.devices()
            guard mine == generation else { return }
            // What the node lists is asked once per screen: a node that cannot say now is asked again with the next read, and until it has said, nothing is offered.
            if offersFirst == nil, let about = try? await source.about() {
                offersFirst = about.has(.firstDeviceApproval)
                nodeTakesRename = about.has(.deviceRename)
            }
            guard mine == generation else { return }
            apply(list)
            let held = await readHeldAtNode()
            guard mine == generation else { return }
            if let held { heldAtNode = held }
            loadFailure = nil
            isLoaded = true
        } catch where DeskStore.isCancelled(error) {
            // The reload (or the screen going away) replaced this read: it says nothing about the node, so what was shown stays.
            return
        } catch {
            guard mine == generation else { return }
            loadFailure = DeskStore.reason(error)
        }
    }

    private func apply(_ list: DeviceList) {
        self.list = list
        rows = DeviceFacts.rows(list, ownKey: ownKey, earlierKey: earlierKey)
        requests = DeviceFacts.requestsFromOthers(list, ownKey: ownKey)
        plans = Dictionary(requests.map { ($0.publicKey, DeviceFacts.addPlan(list, key: $0.publicKey, ownKey: ownKey, offersFirst: offersFirst == true && isKeyInHardware)) }, uniquingKeysWith: { first, _ in first })
        let waiting = Set(requests.map(\.publicKey))
        confirmed = confirmed.filter { waiting.contains($0.key) }
        heldHere = heldHere.filter { waiting.contains($0.key) }
        // A removal's note goes with the device: it is gone when the node stops listing it, and not before.
        let listed = Set(rows.map(\.id))
        removalNotes = removalNotes.filter { listed.contains($0.key) }
        removalFailures = removalFailures.filter { listed.contains($0.key) }
        renameNotes = renameNotes.filter { listed.contains($0.key) }
        renameFailures = renameFailures.filter { listed.contains($0.key) }
    }

    public func dismissRemovedNotice() { removedNotice = nil }

    /// Whether a device can be removed from here: this build has a way to, and the node's list has been read.
    public var offersRemoval: Bool { remover != nil && list != nil }

    /// The way to fix a key the team does not take, from the node's list as last read: `nil` until it is read, and when it does not hold this device.
    public var custodyFix: CustodyFix? {
        // `list` is not observed: reading `isLoaded` and `rows`, which are set with it, is what makes a view that reads this draw again when the list is read.
        guard isLoaded, !rows.isEmpty, let list else { return nil }
        return CustodyFix(list, ownKey: ownKey)
    }

    /// What removing this device comes to, from the node's list as last read.
    public func removalPlan(for row: DeviceFacts.Row) -> DeviceRemovalPlan? {
        list.map { DeviceRemovalPlan(for: row, in: $0, ownKey: ownKey, keptDecisions: keptDecisions(row.id)) }
    }

    /// Removes the device, after the person has confirmed. The device leaves the list when the node stops listing it: not before, and not
    /// while the root's node holds the removal.
    public func remove(_ row: DeviceFacts.Row) async {
        guard let remover, let plan = removalPlan(for: row), !removing.contains(row.id), removalNotes[row.id] == nil else { return }
        removalFailures[row.id] = nil
        guard !plan.isBlocked else {
            removalFailures[row.id] = Ja.Devices.Remove.failed(because: plan.refusal ?? Ja.Devices.Remove.cannotHere)
            return
        }
        removing.insert(row.id)
        defer { removing.remove(row.id) }
        // The list the person confirmed may be old, and the rule about the last device is the client's: it is read again, and the plan
        // is made again from it, before anything is signed. A plan that is not what was confirmed is not carried out.
        await refresh()
        guard loadFailure == nil, let current = removalPlan(for: row), current == plan else {
            removalFailures[row.id] = loadFailure.map { Ja.Devices.Remove.failed(because: $0) } ?? Ja.Devices.Remove.listChanged
            return
        }
        do {
            let results = try await remover.remove(plan)
            say(results, of: plan, row: row, isComplete: true)
            await refresh()
            forgetEarlierKeyIfGone(row)
        } catch let partly as DeviceChangePartlyAnswered {
            say(partly.answered, of: plan, row: row, isComplete: false)
            removalFailures[row.id] = removalWords(partly.cause, hasAnswered: true)
        } catch {
            removalFailures[row.id] = removalWords(error, hasAnswered: false)
        }
    }

    /// Deletes the earlier key's handle when `row` is that key's row and the list just read has every org the row was in and holds the key in none of them (a list that could not be read leaves the old one, which holds it). A removal the
    /// node answered is not one it has made (it may be held for the root's presence), and a list can leave an org out, so only the list is evidence. The key is revoked
    /// by then, so a handle that cannot be deleted costs nothing but the key material it keeps: it is not said as a failure of the removal.
    private func forgetEarlierKeyIfGone(_ row: DeviceFacts.Row) {
        guard row.isEarlierKey, let forgetEarlierKey, let list,
              Set(row.orgs).isSubset(of: Set(list.orgs.map(\.org))),
              !list.orgs.contains(where: { $0.devices.contains { $0.publicKey == row.publicKey } }) else { return }
        try? forgetEarlierKey()
    }

    /// What the node answered, said for the removal. A removal the root's node holds, or an outcome this app does not know that the node
    /// explains, is said as it is and kept on the device's row; anything else that came back took effect, and a node that was asleep says so.
    private func say(_ results: [DeviceChangeResult], of plan: DeviceRemovalPlan, row: DeviceFacts.Row, isComplete: Bool) {
        let held = results.compactMap { result -> String? in
            switch result.outcome {
            case .pending: Ja.Devices.Remove.pendingRoot(command: RootChangeNotice.command)
            case .unknown: Ja.Devices.unknownOutcome(result.message)
            case .applied, .delivered, .queued: nil
            }
        }
        let queued = results.first { $0.outcome == .queued }.map { Ja.Devices.queued($0.message) }
        var lines: [String] = []
        for line in held + [queued].compactMap({ $0 }) where !lines.contains(line) { lines.append(line) }
        if !held.isEmpty {
            removalNotes[row.id] = lines.joined(separator: "\n")
            return
        }
        // A new key is made only when every org took the removal: with one that failed, the key still signs there and can be tried again.
        if plan.isThisDevice && isComplete { didRemoveThisDevice = true }
        var notice = [Ja.Devices.Remove.removed(plan.label)] + lines
        if !plan.stillIn.isEmpty { notice.append(Ja.Devices.Remove.stillIn(plan.stillIn.joined(separator: "、"))) }
        removedNotice = notice.joined(separator: "\n")
    }

    /// What is said for a request that is held, by key: what this device was told when it approved it, and for a request approved
    /// earlier (before the app was closed, or from another device) what the node's list of held changes says of it. A request in it
    /// cannot be approved again.
    public var held: [String: String] {
        var words = heldHere
        for request in requests where heldAtNode.contains(request.deviceId) && words[request.publicKey] == nil {
            words[request.publicKey] = RootChangeNotice.approvedHere
        }
        return words
    }

    /// The devices the node holds an addition of for the owner, or `nil` when it cannot be read: a read that fails leaves what was known, since the screen is about
    /// devices and a held change it cannot read is not an error here.
    private func readHeldAtNode() async -> Set<String>? {
        guard let changes = try? await source.heldChanges() else { return nil }
        return Set(changes.filter { $0.kind == "addDevice" }.compactMap(\.device))
    }

    /// Adds the device that asked, after the person compared the codes. One request at a time.
    /// - Parameter shown: the plan the card showed for the request when it was pressed; the approval is for the orgs that plan names, whatever the list says by now.
    public func confirm(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async {
        let key = request.publicKey
        guard !confirming.contains(key) else { return }
        confirming.insert(key)
        confirmFailures[key] = nil
        defer { confirming.remove(key) }
        do {
            say(try await adder.approve(request, shown: shown), for: request)
            await refresh()
        } catch let partly as DeviceChangePartlyAnswered {
            say(partly.answered, for: request)
            confirmFailures[key] = failureWords(partly.cause, hasAnswered: true)
        } catch DeviceChangeSenderError.planChanged {
            // The list is read again, so that the screen shows what an approval would add the key to now.
            confirmFailures[key] = Ja.Devices.planChanged
            await refresh()
        } catch {
            confirmFailures[key] = failureWords(error, hasAnswered: false)
        }
    }

    /// What a failure says on this screen: the node's or the app's reason; for a signature that was not made, nothing for a cancel (the person said no), what to do for a lock,
    /// and the app's words for anything else. Those words say that nothing was sent, which is not true once an earlier change was answered, so then they say that some org
    /// could not be signed for and that the answers already given stay.
    private func failureWords(_ error: Error, hasAnswered: Bool) -> String? {
        guard let failure = error as? SigningFailure else { return DeskStore.reason(error) }
        if case .other = failure, hasAnswered { return Ja.Failure.couldNotSignSome }
        return failure.words(retry: .tryAgain)
    }

    /// The same for a removal, whose own failures come after the sentence that it did not happen.
    private func removalWords(_ error: Error, hasAnswered: Bool) -> String? {
        error is SigningFailure ? failureWords(error, hasAnswered: hasAnswered) : Ja.Devices.Remove.failed(because: WriteFailure.tail(of: error))
    }

    /// What the node answered, said for the request. A change the root's node holds, or an outcome this app does not know but the
    /// node explains, is not a success: it is said as it is and the request is not approved again. Anything else that came back
    /// is an add (`confirmed`), and a node that was asleep says so.
    private func say(_ results: [DeviceChangeResult], for request: DeviceRequest) {
        let heldWords = results.compactMap { result -> String? in
            switch result.outcome {
            case .pending: RootChangeNotice.approvedHere
            case .unknown: Ja.Devices.unknownOutcome(result.message)
            case .applied, .delivered, .queued: nil
            }
        }
        let queuedWords = results.first { $0.outcome == .queued }.map { Ja.Devices.queued($0.message) }
        guard !heldWords.isEmpty else {
            confirmed[request.publicKey] = queuedWords ?? Ja.Devices.confirmed(request.label)
            return
        }
        var lines: [String] = []
        for line in heldWords + [queuedWords].compactMap({ $0 }) where !lines.contains(line) { lines.append(line) }
        heldHere[request.publicKey] = lines.joined(separator: "\n")
    }
}

private struct NoDevices: DevicesSource, DeviceApprover {
    func about() async throws -> About { About(capabilities: []) }
    func devices() async throws -> DeviceList { throw NodeError.notSignedIn }
    func heldChanges() async throws -> [RootChangeRef] { throw NodeError.notSignedIn }
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] { throw NodeError.notSignedIn }
}
