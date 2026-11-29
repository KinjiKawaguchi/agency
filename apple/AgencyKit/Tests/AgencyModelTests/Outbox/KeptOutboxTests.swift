import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A kept item that is not a decision: what a second kind needs to be kept, sent again, and let go of by the outbox.
private struct KeptNote: KeptItem {
    let id: String
    let itemID: String
    var attempts = 0
    var nextAttemptAt: Date?
    var failureReason: String?
    var isFinal = false

    var isFinallyRefused: Bool { failureReason != nil && isFinal }

    func isDue(at now: Date) -> Bool { !isFinallyRefused && (nextAttemptAt ?? .distantPast) <= now }

    mutating func recordFailure(reason: String, isFinal: Bool, retryAt: Date?) {
        attempts += 1
        failureReason = reason
        self.isFinal = isFinal
        nextAttemptAt = isFinal ? nil : retryAt
    }

    mutating func readyToSendAgain() {
        failureReason = nil
        isFinal = false
        nextAttemptAt = nil
    }
}

private final class Held: @unchecked Sendable {
    private let lock = NSLock()
    private var notes: [KeptNote]
    var failsToWrite = false
    init(_ notes: [KeptNote] = []) { self.notes = notes }
    var kept: [KeptNote] { lock.withLock { notes } }
    var store: KeptStore<KeptNote> {
        KeptStore(
            load: { self.lock.withLock { self.notes } },
            save: { next in
                try self.lock.withLock {
                    if self.failsToWrite { throw OutboxError.notKept }
                    self.notes = next
                }
            }
        )
    }
}

private final class Sent: @unchecked Sendable {
    private let lock = NSLock()
    private var answers: [Error?]
    private var seen: [String] = []
    init(_ answers: [Error?]) { self.answers = answers }
    var ids: [String] { lock.withLock { seen } }
    func take(_ note: KeptNote) throws {
        try lock.withLock {
            seen.append(note.id)
            if !answers.isEmpty, let failure = answers.removeFirst() { throw failure }
        }
    }
}

private let startOfDay = Date(timeIntervalSince1970: 1_800_000_000)

@MainActor
@Suite("Kept outbox")
struct KeptOutboxTests {
    private func outbox(_ held: Held, _ sent: Sent, now: @escaping @Sendable () -> Date = { startOfDay }) -> KeptOutbox<KeptNote> {
        KeptOutbox(store: held.store, submit: { try sent.take($0) }, now: now)
    }

    @Test("keeps an item of any kind before anything else, and the node taking it removes it and keeps its desk item off the pile for the flush")
    func keepsAndSends() async throws {
        let held = Held()
        let sent = Sent([nil])
        let outbox = outbox(held, sent)
        try outbox.keep(KeptNote(id: "n-1", itemID: "item-1"))
        #expect(held.kept.map(\.id) == ["n-1"])
        #expect(outbox.decidedItemIDs == ["item-1"])
        await outbox.flush()
        #expect(sent.ids == ["n-1"])
        #expect(held.kept.isEmpty)
        #expect(outbox.entries.isEmpty)
    }

    @Test("refuses an item that cannot be written, and one for a desk item that already has one kept")
    func refusesWhatItCannotKeep() throws {
        let held = Held()
        let outbox = outbox(held, Sent([]))
        held.failsToWrite = true
        #expect(throws: OutboxError.notKept) { try outbox.keep(KeptNote(id: "n-1", itemID: "item-1")) }
        #expect(outbox.entries.isEmpty)
        held.failsToWrite = false
        try outbox.keep(KeptNote(id: "n-1", itemID: "item-1"))
        #expect(throws: OutboxError.alreadyDecided) { try outbox.keep(KeptNote(id: "n-2", itemID: "item-1")) }
    }

    @Test("a try that fails for a reason another try may mend waits its backoff, and one the node refused for good waits for the owner, who may discard it")
    func retriesAndDiscards() async throws {
        let held = Held()
        let sent = Sent([NodeError.http(status: 503, message: "busy"), NodeError.http(status: 403, message: "not yours")])
        let outbox = outbox(held, sent)
        try outbox.keep(KeptNote(id: "n-1", itemID: "item-1"))
        await outbox.flush()
        #expect(outbox.entries.first?.attempts == 1)
        #expect(outbox.entries.first?.nextAttemptAt == startOfDay.addingTimeInterval(5))
        #expect(!outbox.discard("n-1"))
        await outbox.sendAgain("n-1")
        #expect(outbox.failed.map(\.id) == ["n-1"])
        #expect(outbox.retryAt == nil)
        #expect(outbox.discard("n-1"))
        #expect(held.kept.isEmpty)
    }

    @Test("an ended sign-in stops the sending and drops nothing")
    func signInEnded() async throws {
        let held = Held()
        let sent = Sent([NodeError.sessionExpired, nil])
        let outbox = outbox(held, sent)
        try outbox.keep(KeptNote(id: "n-1", itemID: "item-1"))
        await outbox.flush()
        #expect(outbox.needsSignIn)
        #expect(held.kept.map(\.id) == ["n-1"])
        await outbox.signInRan()
        #expect(held.kept.isEmpty)
    }
}
