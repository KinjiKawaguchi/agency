import AgencyAPI
import AgencyProtocol
import Foundation

/// The key store, as moving a key needs it. The app's is the Keychain with the Secure Enclave; tests use a stand-in.
public protocol KeyMoveVault: Sendable {
    /// Makes a key of the kind made now and keeps it apart from the one in use, where the loader does not look. A key staged by an earlier try is the one returned.
    func stageNewKey(host: String) throws -> any DeviceSigner
    /// Makes the staged key the one in use: the loader finds it first from now on. The earlier key stays stored.
    func promoteStagedKey(host: String) throws
    /// Deletes the earlier key's handle.
    func deleteEarlierKey(host: String) throws
}

/// What moving the key came to.
public enum KeyMoveOutcome: Equatable, Sendable {
    /// The new key is in use, the earlier one is removed from the node's list and its handle is deleted.
    case moved
    /// The new key is in use, and the earlier one could not be removed, so it is still listed and its handle is kept: why.
    case movedEarlierKept(String)
    /// The node has not taken the new key's addition (the root's node holds it for its owner): the earlier key is still the one in use.
    case additionNotTaken
}

public enum KeyMoveError: Error, Equatable, Sendable {
    /// Decisions signed with the earlier key are kept on this phone, waiting to be sent: removing the key would make each of them fail for good.
    case decisionsKept(KeptDecisions)
    case cannotMakeKey(String)
    /// The node did not take the new key's request to be added: why.
    case notAsked(String)
}

/// Moves this device's key to a new one of the kind made now (a key that takes the passcode) without a window in which the device cannot sign, and without a
/// terminal: the new key asks to be added, **the earlier key adds it and is the one in use until the node has taken the addition**, then the new key becomes the one
/// in use, the earlier key signs its own removal from the node's list, and only then is its handle deleted. Every step reads the node's list again, so a try that
/// stopped anywhere is finished by the next one, and nothing is lost by stopping: the key in use always signs for a device the node lists.
@MainActor
public struct KeyMover {
    private let host: String
    private let vault: any KeyMoveVault
    private let node: any PairingClient
    private let adder: any DeviceAdder
    private let remover: any DeviceRemover
    private let label: String
    private let earlier: DevicePublicKey
    private let keptDecisions: @MainActor () -> KeptDecisions

    /// - Parameters:
    ///   - adder: signs with the earlier key. - remover: the same, for the removal of the earlier key.
    ///   - label: what the list shows for this device, which the new key asks to be added as.
    ///   - keptDecisions: what is known of the decisions signed with the earlier key that are kept on this phone.
    public init(
        host: String, vault: any KeyMoveVault, node: any PairingClient, adder: any DeviceAdder, remover: any DeviceRemover, label: String,
        earlier: DevicePublicKey, keptDecisions: @escaping @MainActor () -> KeptDecisions
    ) {
        self.host = host
        self.vault = vault
        self.node = node
        self.adder = adder
        self.remover = remover
        self.label = label
        self.earlier = earlier
        self.keptDecisions = keptDecisions
    }

    public func move() async throws -> KeyMoveOutcome {
        let kept = keptDecisions()
        guard kept == .noneKept else { throw KeyMoveError.decisionsKept(kept) }
        let new = try stagedKey()
        var list = try await node.devices()
        if !Self.isListedWhereListed(new.publicKey, earlier: earlier, in: list) {
            try await ask(new, in: list)
            list = try await node.devices()
            guard let request = list.requests.first(where: { $0.publicKey == new.publicKey.string }) else { throw KeyMoveError.notAsked(Ja.Key.Move.noRequest) }
            _ = try await adder.add(request)
            list = try await node.devices()
            // Only a list that holds the new key where the earlier one is says the node has taken it: an answer that says "held" or "queued" does not.
            guard Self.isListedWhereListed(new.publicKey, earlier: earlier, in: list) else { return .additionNotTaken }
        }
        try vault.promoteStagedKey(host: host)
        return await removeEarlier(in: list)
    }

    private func stagedKey() throws -> any DeviceSigner {
        do { return try vault.stageNewKey(host: host) } catch { throw KeyMoveError.cannotMakeKey("\(error)") }
    }

    /// The new key asks to be added, unless the node already has its request.
    private func ask(_ new: any DeviceSigner, in list: DeviceList) async throws {
        guard !list.requests.contains(where: { $0.publicKey == new.publicKey.string }) else { return }
        let pairing = PairingStore(client: node, key: new.publicKey, label: label, custody: new.custody)
        await pairing.requestAdd()
        if case .failed(let reason) = pairing.status { throw KeyMoveError.notAsked(reason) }
    }

    /// The earlier key signs its own removal, and its handle is deleted only once that is signed and sent. Past this point the new key is in use, so a failure here is
    /// not a failure of the move: the earlier entry stays listed and its handle stays, and the person is told.
    private func removeEarlier(in list: DeviceList) async -> KeyMoveOutcome {
        guard let row = DeviceFacts.rows(list, ownKey: earlier.string).first(where: \.isThisPhone) else { return .moved }
        let plan = DeviceRemovalPlan(for: row, in: list, ownKey: earlier.string)
        guard plan.canConfirm else { return .movedEarlierKept(plan.refusal ?? Ja.Devices.Remove.cannotHere) }
        do {
            _ = try await remover.remove(plan)
        } catch {
            return .movedEarlierKept(DeskStore.reason(error))
        }
        do {
            try vault.deleteEarlierKey(host: host)
        } catch {
            return .movedEarlierKept("\(error)")
        }
        return .moved
    }

    /// What the person is told when the move stopped with an error: the key in use is still the earlier one, or the new one is, as the step it stopped at says.
    public static func said(_ error: any Error) -> String {
        switch error {
        case KeyMoveError.decisionsKept: Ja.Key.Move.decisionsKept
        case KeyMoveError.cannotMakeKey(let reason): Ja.Key.Move.cannotMake(reason)
        case KeyMoveError.notAsked(let reason): Ja.Key.Move.failed(reason)
        default: Ja.Key.Move.failed(DeskStore.reason(error))
        }
    }

    /// Whether the node lists `key` in every org that lists the earlier key, and the earlier key is listed somewhere.
    static func isListedWhereListed(_ key: DevicePublicKey, earlier: DevicePublicKey, in list: DeviceList) -> Bool {
        let listing = list.orgs.filter { $0.devices.contains { $0.publicKey == earlier.string } }
        return !listing.isEmpty && listing.allSatisfy { $0.devices.contains { $0.publicKey == key.string } }
    }
}
