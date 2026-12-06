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
    /// The earlier key could not sign the addition (a locked biometry): the new key's request waits at the node under this pairing code, for another added device or
    /// the node's terminal to add it without the earlier key. Nothing is promoted, removed or deleted.
    case earlierCannotSign(SigningFailure, code: String)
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
        // The orgs that list the earlier key as the move starts. Every later read is held to them: a read that leaves one out says nothing of it.
        let start = Self.orgs(listing: earlier, in: list)
        if !Self.isListedWhereListed(new.publicKey, earlier: earlier, start: start, in: list) {
            try await ask(new, in: list)
            list = try await node.devices()
            guard let request = list.requests.first(where: { $0.publicKey == new.publicKey.string }) else { throw KeyMoveError.notAsked(Ja.Key.Move.noRequest) }
            try await addWithEarlierKey(request)
            list = try await node.devices()
            // Only a list that holds the new key where the earlier one is says the node has taken it: an answer that says "held" or "queued" does not.
            guard Self.isListedWhereListed(new.publicKey, earlier: earlier, start: start, in: list) else { return .additionNotTaken }
        }
        try vault.promoteStagedKey(host: host)
        return await removeEarlier(in: list, start: start)
    }

    /// The earlier key signs the addition of the new one. A key that cannot sign (not a cancel, which says nothing) leaves the new key's code to be approved elsewhere.
    private func addWithEarlierKey(_ request: DeviceRequest) async throws {
        do {
            _ = try await adder.add(request)
        } catch let failure as SigningFailure where failure.words != nil {
            throw KeyMoveError.earlierCannotSign(failure, code: request.pairingCode)
        }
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

    /// The earlier key signs its own removal, and its handle is deleted only when the node's list, read again, has every org that listed it as the move
    /// started (`start`) and holds it in none. A removal the node answered is not one it has made: it may be held for the root's presence, and a list can
    /// leave an org out. Past the promotion the new key is in use, so a failure here is not a failure of the move: the earlier entry stays listed and its
    /// handle stays, and the person is told.
    private func removeEarlier(in current: DeviceList, start: Set<String>) async -> KeyMoveOutcome {
        if Self.lists(earlier, in: current) {
            if let reason = await signRemoval(in: current) { return .movedEarlierKept(reason) }
            let list: DeviceList
            do { list = try await node.devices() } catch { return .movedEarlierKept(DeskStore.reason(error)) }
            guard Self.holdsEvery(start, in: list) else { return .movedEarlierKept(Ja.Key.Move.orgNotRead) }
            guard !Self.lists(earlier, in: list) else { return .movedEarlierKept(Ja.Key.Move.removalNotTaken) }
        }
        do {
            try vault.deleteEarlierKey(host: host)
        } catch {
            return .movedEarlierKept("\(error)")
        }
        return .moved
    }

    /// Signs and sends the removal of the earlier key in every org that lists it; why it could not, or nil.
    private func signRemoval(in list: DeviceList) async -> String? {
        guard let row = DeviceFacts.rows(list, ownKey: earlier.string).first(where: \.isThisPhone) else { return Ja.Devices.Remove.cannotHere }
        let plan = DeviceRemovalPlan(for: row, in: list, ownKey: earlier.string)
        guard plan.canConfirm else { return plan.refusal ?? Ja.Devices.Remove.cannotHere }
        do {
            _ = try await remover.remove(plan)
            return nil
        } catch {
            return DeskStore.reason(error)
        }
    }

    /// What the person is told when the move stopped with an error: the key in use is still the earlier one, or the new one is, as the step it stopped at says. When the
    /// earlier key could not sign (a locked biometry, or a confirmation that was cancelled) the signer's own words are said, or nothing for a cancel: the staged key and the
    /// earlier handle are kept, and the next try goes on from where this one stopped.
    public static func said(_ error: any Error) -> String? {
        switch error {
        case let failure as SigningFailure: failure.words
        case KeyMoveError.earlierCannotSign(let failure, let code): [failure.words, Ja.Key.Move.fromAnother(code)].compactMap { $0 }.joined(separator: " ")
        case KeyMoveError.decisionsKept: Ja.Key.Move.decisionsKept
        case KeyMoveError.cannotMakeKey(let reason): Ja.Key.Move.cannotMake(reason)
        case KeyMoveError.notAsked(let reason): Ja.Key.Move.failed(reason)
        default: Ja.Key.Move.failed(DeskStore.reason(error))
        }
    }

    /// Whether the node's list holds `key` in some org.
    static func lists(_ key: DevicePublicKey, in list: DeviceList) -> Bool {
        list.orgs.contains { $0.devices.contains { $0.publicKey == key.string } }
    }

    /// The orgs of the list that hold `key`.
    static func orgs(listing key: DevicePublicKey, in list: DeviceList) -> Set<String> {
        Set(list.orgs.filter { $0.devices.contains { $0.publicKey == key.string } }.map(\.org))
    }

    /// Whether the list has every org of `orgs`: a list can leave one out (the node answers none for a directory it cannot read, and skips an entry that does
    /// not parse), and what it says of the others is then no proof of that one.
    static func holdsEvery(_ orgs: Set<String>, in list: DeviceList) -> Bool {
        orgs.isSubset(of: Set(list.orgs.map(\.org)))
    }

    /// Whether the list has every org that listed the earlier key as the move started (`start`), lists `key` in some org at all, and in every org that
    /// still lists the earlier key (it may be gone from an org by now: another device or the terminal may have removed it).
    static func isListedWhereListed(_ key: DevicePublicKey, earlier: DevicePublicKey, start: Set<String>, in list: DeviceList) -> Bool {
        guard holdsEvery(start, in: list) else { return false }
        return !orgs(listing: key, in: list).isEmpty && orgs(listing: earlier, in: list).isSubset(of: orgs(listing: key, in: list))
    }
}
