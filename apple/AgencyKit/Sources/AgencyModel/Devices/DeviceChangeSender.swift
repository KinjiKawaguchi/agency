import AgencyAPI
import AgencyProtocol
import Foundation

/// What adding a device needs from the node. `NodeClient` is the real one.
public protocol DeviceChangePoster: Sendable {
    func me() async throws -> Me
    /// What the node says of itself, for the capability `firstDeviceApproval`.
    func about() async throws -> About
    func devices() async throws -> DeviceList
    func refreshSession() async throws -> Session
    func nodeNow() async -> Date
    func submitDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult
    /// The approval of an account's first device in an org (`POST /api/devices/first`).
    func submitFirstDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult
}

extension NodeClient: DeviceChangePoster {}

public enum DeviceChangeSenderError: Error, Equatable, LocalizedError, Sendable {
    /// The request's key is not a key, or its id or code is not the one its key makes.
    case malformedRequest
    /// The code the node showed is not the code the key makes: the person would compare the wrong one.
    case codeMismatch
    /// No org holds both this device and lacks the new one.
    case nowhereToAdd
    /// The device that asked states a custody this app does not know: it cannot vouch for it, so it adds nothing.
    case unknownCustody
    /// The removal is one the client does not make: the person's last device in an org, or no org this device can sign for.
    case nowhereToRemove
    /// The name cannot be sent: empty, or longer than the node takes. The screen checks first, so this is for a change that got past it.
    case unusableName
    /// The home node refused to add the account's first device in this org from this device (`POST /api/devices/first`): the status it answered.
    case firstDeviceRefused(org: String, status: Int)
    /// The node's list has changed since the screen showed which orgs an approval adds the key to: nothing was signed.
    case planChanged

    public var errorDescription: String? {
        switch self {
        case .malformedRequest: Ja.Devices.malformedRequest
        case .codeMismatch: Ja.Devices.codeMismatch
        case .nowhereToAdd: Ja.Devices.nowhereToAdd
        case .unknownCustody: Ja.Devices.unknownCustody
        case .nowhereToRemove: Ja.Devices.Remove.cannotHere
        case .unusableName: Ja.Devices.Rename.long
        case .firstDeviceRefused(let org, let status): Ja.Devices.FirstDevice.refused(status: status, org: org)
        case .planChanged: Ja.Devices.planChanged
        }
    }
}

/// A later org's change failed after the node had answered the changes before it: what it answered is not lost with the failure.
public struct DeviceChangePartlyAnswered: Error, Sendable {
    public let answered: [DeviceChangeResult]
    public let cause: any Error
}

/// Adds another device to the person's orgs: for each org that lacks it and that holds this device, a
/// change is built, stamped with the node's time, signed after Face ID, and posted. This device signs
/// as the id the node gave it in that org.
public struct DeviceChangeSender: Sendable {
    let poster: any DeviceChangePoster
    let signer: any DeviceSigner

    public init(poster: any DeviceChangePoster, signer: any DeviceSigner) {
        self.poster = poster
        self.signer = signer
    }

    /// - Returns: what the node answered for each org, in the order they were added.
    /// - Throws: `DeviceChangePartlyAnswered` when a change fails after an earlier one was answered; the failure itself otherwise.
    public func add(_ request: DeviceRequest) async throws -> [DeviceChangeResult] {
        try await add(request, lowering: nil)
    }

    /// Adds the key to the orgs that list this device, with no screen that showed which: what a move of this app's own key does. An org where the account has no
    /// device yet is never one of them.
    /// - Parameter lowering: a custody lower than the one the device asked for, which is signed instead; one that is not lower is ignored.
    public func add(_ request: DeviceRequest, lowering: Custody?) async throws -> [DeviceChangeResult] {
        try await send(request, lowering: lowering, shown: nil)
    }

    /// Adds the key to the orgs the screen showed, and to no other: the plan is made again from the node's list at the time of the tap, and an approval adds the key only
    /// where the person was told it would. A list that has changed since, so that the plan adds to another org (or to fewer), signs nothing and says so, and the screen reads again.
    /// - Throws: `DeviceChangeSenderError.planChanged` when the orgs the key would be added to are not the ones shown.
    public func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan, lowering: Custody? = nil) async throws -> [DeviceChangeResult] {
        try await send(request, lowering: lowering, shown: shown)
    }

    private func send(_ request: DeviceRequest, lowering: Custody?, shown: DeviceFacts.AddPlan?) async throws -> [DeviceChangeResult] {
        let key = try verified(request)
        // What the device said of where its key is kept is signed as it said it, or lower, never higher; a word this app does not know is no
        // word it can vouch for. The node holds the add for the root's presence when this device keeps its own key less well (docs/protocol.md).
        let custody = try CustodyRule.toSign(requested: request.custody, lowered: lowering)
        _ = try await poster.refreshSession()
        let me = try await poster.me()
        let list = try await poster.devices()
        let own = signer.publicKey.string
        let offersFirst = shown == nil ? false : try await offersFirstDevices()
        let plan = DeviceFacts.addPlan(list, key: key.string, ownKey: own, offersFirst: offersFirst)
        if let shown, !plan.addsTheOrgs(of: shown) { throw DeviceChangeSenderError.planChanged }
        guard plan.canApprove else { throw DeviceChangeSenderError.nowhereToAdd }
        var results: [DeviceChangeResult] = []
        for (target, isFirst) in plan.targets.map({ ($0, false) }) + plan.firsts.map({ ($0, true) }) {
            let signed = try await signedAdd(of: request, key: key, custody: custody, to: target, account: me.account.id)
            do {
                results.append(try await isFirst ? poster.submitFirstDeviceChange(signed) : poster.submitDeviceChange(signed))
            } catch {
                let cause = isFirst ? Self.refusal(error, org: target.org) : error
                if results.isEmpty { throw cause }
                throw DeviceChangePartlyAnswered(answered: results, cause: cause)
            }
        }
        return results
    }

    /// Whether this device may approve an account's first device in an org: the home node lists `firstDeviceApproval`, and this device's key is kept in
    /// hardware (the node refuses any other, and asking would only make the person confirm with Face ID for nothing).
    private func offersFirstDevices() async throws -> Bool {
        guard signer.ownCustody?.word == .hardware else { return false }
        do {
            return try await poster.about().has(.firstDeviceApproval)
        } catch NodeError.http(404, _) {
            return false
        }
    }

    /// The change that adds the device that asked to `target.org`, stamped with the node's time and signed after Face ID as `target.signer`.
    private func signedAdd(of request: DeviceRequest, key: DevicePublicKey, custody: Custody?, to target: DeviceFacts.AddPlan.Target, account: String) async throws -> SignedDeviceChange {
        let now = Timestamp.string(from: await poster.nodeNow())
        let change = DeviceChange(
            org: target.org, account: account,
            operation: .add(.init(id: request.deviceId, label: request.rawLabel, publicKey: key.string, addedAt: now, custody: custody)), at: now
        )
        try change.validate()
        let text = try signedText(kind: .device, body: change.json)
        let signature = try await signer.sign(text, reason: Ja.Devices.faceIDReason(request.label))
        return SignedDeviceChange(change: change, signer: target.signer, signature: signature.base64EncodedString())
    }

    /// A refusal the node documents for the first device's route, said in the app's words; any other failure as it is.
    private static func refusal(_ error: any Error, org: String) -> any Error {
        guard case NodeError.http(let status, _) = error, [400, 403, 404, 409].contains(status) else { return error }
        return DeviceChangeSenderError.firstDeviceRefused(org: org, status: status)
    }

    /// Removes a device of the person's from each org the plan names: a change for each, stamped with the node's time, signed after Face ID by
    /// this device as its own id in that org, and posted. What is signed is the id of the device as the node gave it, never a shown one.
    /// - Returns: what the node answered for each org, in the order they were sent.
    /// - Throws: `DeviceChangePartlyAnswered` when a change fails after an earlier one was answered; the failure itself otherwise.
    public func remove(_ plan: DeviceRemovalPlan) async throws -> [DeviceChangeResult] {
        guard !plan.isBlocked else { throw DeviceChangeSenderError.nowhereToRemove }
        _ = try await poster.refreshSession()
        let me = try await poster.me()
        var changes: [DeviceChange] = []
        for target in plan.targets {
            let now = Timestamp.string(from: await poster.nodeNow())
            let change = DeviceChange(org: target.org, account: me.account.id, operation: .remove(target.deviceID), at: now)
            try change.validate()
            changes.append(change)
        }
        // All of them are signed on one confirmation, before the first is sent: the person is asked once for what the confirmation listed.
        let texts = try changes.map { try signedText(kind: .device, body: $0.json) }
        let signatures = try await signer.signEach(texts, reason: Ja.Devices.Remove.faceIDReason(plan.label, orgs: plan.targets.count))
        var results: [DeviceChangeResult] = []
        for (index, target) in plan.targets.enumerated() {
            let signed = SignedDeviceChange(change: changes[index], signer: target.signer, signature: signatures[index].base64EncodedString())
            do {
                results.append(try await poster.submitDeviceChange(signed))
            } catch where !results.isEmpty {
                throw DeviceChangePartlyAnswered(answered: results, cause: error)
            }
        }
        return results
    }

    /// The request's key, once the node's id and code for it are checked against the key itself. A node
    /// that showed a different code would have the person compare the wrong one and add a different key.
    private func verified(_ request: DeviceRequest) throws -> DevicePublicKey {
        guard let key = try? DevicePublicKey(string: request.publicKey), request.deviceId == key.fingerprint.deviceID else {
            throw DeviceChangeSenderError.malformedRequest
        }
        guard request.pairingCode == key.fingerprint.pairingCode else { throw DeviceChangeSenderError.codeMismatch }
        return key
    }
}
