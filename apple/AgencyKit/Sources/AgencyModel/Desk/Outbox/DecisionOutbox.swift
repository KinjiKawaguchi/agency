import AgencyAPI
import Foundation
import Observation

/// Where the kept decisions live between launches. A write that fails throws: a decision that cannot be kept is not accepted.
public protocol OutboxStorage: Sendable {
    /// What is kept. An empty list means nothing is: a file that exists and cannot be read now throws, and is not taken for an empty one.
    func load() throws -> [PendingDecision]
    func save(_ entries: [PendingDecision]) throws
}

/// What sends a kept decision to the node. `NodeClient` is the real one.
public protocol DecisionSubmitter: Sendable {
    func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult
}

extension NodeClient: DecisionSubmitter {}

public enum OutboxError: Error, Equatable, Sendable {
    /// The decision could not be written to the device, so it was not accepted: nothing is promised that a kill could lose.
    case notKept
    /// The item already has a decision kept.
    case alreadyDecided
}

/// What the outbox says of the decisions kept on the device, for a question that is not about sending them.
public enum KeptDecisions: Equatable, Sendable {
    case noneKept
    /// Some are kept and wait to be sent, or to be discarded when the node refused them for good.
    case kept
    /// The file of kept decisions cannot be read now, so nothing is known of what is in it.
    case unreadable
}

/// The decisions the owner has made and the node has not yet taken (agency#447): a `KeptOutbox` of `PendingDecision`s, sent with the
/// `DecisionSubmitter`. A decision is written here, signed, before the desk moves on; it leaves only when the node has taken it (any 2xx), or
/// when the owner discards a failed one. Sending is the same envelope each time, so a lost answer and a resend never make two decisions.
@MainActor
public final class DecisionOutbox: KeptOutbox<PendingDecision> {
    public init(storage: any OutboxStorage, submitter: any DecisionSubmitter, now: @escaping @Sendable () -> Date = { Date() }) {
        super.init(
            store: KeptStore(load: { try storage.load() }, save: { try storage.save($0) }),
            submit: { decision in _ = try await submitter.submit(decision.signed, org: decision.org, team: decision.team) },
            now: now
        )
    }

    /// What a device's removal asks: the key that signed a kept decision must not be taken away until the node has taken it. Kept decisions that
    /// cannot be read now are not known to be none, and a removal waits for them as well, for a different reason.
    public var keptDecisions: KeptDecisions {
        if !isReadable { return .unreadable }
        return entries.isEmpty ? .noneKept : .kept
    }

    /// Whether a kept decision was signed by the device `deviceID` (its id in the org, as the decision names it): removing that device would
    /// make the node refuse the decision for good. After a key reset these are the old device's, which stays listed until it is removed.
    public func isSigned(by deviceID: String) -> Bool {
        entries.contains { $0.signer == deviceID }
    }
}

/// Kept in memory: for tests.
public final class MemoryOutboxStorage: OutboxStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var stored: [PendingDecision]
    public var failsToWrite = false
    public var failsToRead = false

    public init(_ entries: [PendingDecision] = []) { stored = entries }

    /// What is kept, for a test to look at.
    public var entries: [PendingDecision] { lock.withLock { stored } }

    public func load() throws -> [PendingDecision] {
        try lock.withLock {
            if failsToRead { throw OutboxError.notKept }
            return stored
        }
    }

    public func save(_ entries: [PendingDecision]) throws {
        try lock.withLock {
            if failsToWrite { throw OutboxError.notKept }
            stored = entries
        }
    }
}
