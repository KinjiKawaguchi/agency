import AgencyAPI
import Foundation

/// Where the kept messages live between launches. A write that fails throws: a message that cannot be kept is not accepted. The same shape as the decisions'
/// storage, for messages: one file for each home node, written by the app.
public protocol MessageOutboxStorage: Sendable {
    /// What is kept. An empty list means nothing is: a file that exists and cannot be read now throws, and is not taken for an empty one.
    func load() throws -> [PendingMessage]
    func save(_ entries: [PendingMessage]) throws
}

/// What sends a kept message to the node. `NodeClient` is the real one.
public protocol MessageSubmitter: Sendable {
    func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult
}

extension NodeClient: MessageSubmitter {}

/// The messages the owner has written and the node has not yet taken: a `KeptOutbox` of `PendingMessage`s. A message is written here, signed, before the
/// composer clears; it leaves only when the node has taken it (any 2xx), or when the owner discards a failed one. Sending is the same signed message each
/// time, so a lost answer and a resend never make two messages.
@MainActor
public final class MessageOutbox: KeptOutbox<PendingMessage> {
    public init(storage: any MessageOutboxStorage, submitter: any MessageSubmitter, now: @escaping @Sendable () -> Date = { Date() }) {
        super.init(
            store: KeptStore(load: { try storage.load() }, save: { try storage.save($0) }),
            submit: { message in _ = try await submitter.submit(message.signed, org: message.org, team: message.team) },
            keepsTaken: true,
            now: now
        )
    }

    /// The kept messages of one conversation, oldest first.
    public func entries(org: String, team: String, talkWith: String) -> [PendingMessage] {
        entries.filter { $0.isIn(org: org, team: team, talkWith: talkWith) }
    }

    /// The messages of one conversation that the node took and whose conversation has not been read since, oldest first: the conversation shows them where they were written
    /// until the node's own copy is read, and then shows that.
    public func taken(org: String, team: String, talkWith: String) -> [PendingMessage] {
        takenItems.filter { $0.isIn(org: org, team: team, talkWith: talkWith) }
    }
}

/// Kept in memory: for tests.
public final class MemoryMessageStorage: MessageOutboxStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var stored: [PendingMessage]
    public var failsToWrite = false
    public var failsToRead = false

    public init(_ entries: [PendingMessage] = []) { stored = entries }

    /// What is kept, for a test to look at.
    public var entries: [PendingMessage] { lock.withLock { stored } }

    public func load() throws -> [PendingMessage] {
        try lock.withLock {
            if failsToRead { throw OutboxError.notKept }
            return stored
        }
    }

    public func save(_ entries: [PendingMessage]) throws {
        try lock.withLock {
            if failsToWrite { throw OutboxError.notKept }
            stored = entries
        }
    }
}

/// Kept in one file: JSON, written whole and atomically, so that a kill in the middle of a write leaves the one before it. A file that is not there is nothing
/// kept; one that is there and cannot be read throws, and is never taken for an empty one (writing then would replace what is in it).
public struct FileMessageStorage: MessageOutboxStorage {
    private let url: URL

    public init(url: URL) { self.url = url }

    public func load() throws -> [PendingMessage] {
        guard FileManager.default.fileExists(atPath: url.path) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try decoder.decode([PendingMessage].self, from: Data(contentsOf: url))
    }

    public func save(_ entries: [PendingMessage]) throws {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try encoder.encode(entries).write(to: url, options: .atomic)
    }
}
