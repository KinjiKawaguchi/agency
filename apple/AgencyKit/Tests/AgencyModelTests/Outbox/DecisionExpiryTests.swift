import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// A decision signed longer ago than the protocol allows is refused by the node, so the device does not send it: it stops, says so, and the owner discards it and decides again.
/// The property: no send is made for an envelope whose age, by this device's clock, is over `EnvelopeAge.maxSeconds`, and none is withheld that is not.
@MainActor
@Suite("A kept decision that is too old is not sent")
struct DecisionExpiryTests {
    private final class Submitter: DecisionSubmitter, @unchecked Sendable {
        private let lock = NSLock()
        private var seen: [String] = []
        private let error: Error?
        init(error: Error? = nil) { self.error = error }
        var sent: [String] { lock.withLock { seen } }
        func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
            lock.withLock { seen.append(decision.envelope.id) }
            if let error { throw error }
            return try JSONDecoder().decode(DecisionResult.self, from: Data(#"{"outcome":"queued"}"#.utf8))
        }
    }

    private let now = Date(timeIntervalSince1970: 1_800_000_000)

    /// A decision made `age` seconds before `now`, written as the device writes a time: whole seconds.
    private func decision(_ number: Int, age: TimeInterval, at text: String? = nil) -> PendingDecision {
        let envelope = DecisionEnvelope(
            id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "r-\(number)", text: "ok", choice: "a", account: "alice",
            at: text ?? Timestamp.string(from: now.addingTimeInterval(-age))
        )
        return PendingDecision(
            itemID: "acme:app:r-\(number)", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: "Title \(number)", choiceLabel: "Yes"),
            isComment: false, createdAt: now
        )
    }

    private func outbox(_ entries: [PendingDecision], submitter: Submitter = Submitter()) throws -> (DecisionOutbox, Submitter, MemoryOutboxStorage) {
        let storage = MemoryOutboxStorage()
        try storage.save(entries)
        let now = now
        return (DecisionOutbox(storage: storage, submitter: submitter, now: { now }), submitter, storage)
    }

    private let limit = TimeInterval(EnvelopeAge.maxSeconds)

    @Test("one over the limit is not sent, stops for good with no reason, and can be let go of; the request stays off the pile until then")
    func stops() async throws {
        let (outbox, submitter, storage) = try outbox([decision(1, age: limit + 1)])
        await outbox.flush()
        #expect(submitter.sent.isEmpty, "not one send is made for it")
        let entry = try #require(outbox.entries.first)
        #expect(entry.isExpired && entry.isFinallyRefused && entry.failure?.reason == "" && entry.nextAttemptAt == nil && entry.attempts == 0)
        #expect(outbox.failed.map(\.id) == ["id-1"] && outbox.decidedItemIDs.contains(entry.itemID))
        #expect(storage.entries.first?.isExpired == true, "what stopped is what is kept")
        #expect(outbox.discard("id-1") && outbox.entries.isEmpty && storage.entries.isEmpty)
    }

    @Test("it is not tried again, whatever happens after", arguments: [0, 1])
    func staysStopped(extraFlushes: Int) async throws {
        let (outbox, submitter, _) = try outbox([decision(1, age: limit + 1)])
        await outbox.flush()
        for _ in 0..<extraFlushes { await outbox.flush() }
        #expect(submitter.sent.isEmpty && outbox.retryAt == nil && outbox.nextDue == nil)
        await outbox.sendAgain("id-1")
        #expect(submitter.sent.isEmpty && outbox.entries.first?.isExpired == true, "sending it again is no way round")
    }

    @Test("the limit itself, and less than a second over it, are sent: whole seconds, over the limit")
    func boundary() async throws {
        let (outbox, submitter, _) = try outbox([decision(1, age: limit), decision(2, age: limit - 1), decision(3, age: limit + 1)])
        await outbox.flush()
        #expect(Set(submitter.sent) == ["id-1", "id-2"])
        #expect(outbox.entries.map(\.id) == ["id-3"] && outbox.entries[0].isExpired)
    }

    @Test("a decision made now is sent beside one that is too old, in the same pass")
    func besideAFresh() async throws {
        let (outbox, submitter, _) = try outbox([decision(1, age: limit + 100), decision(2, age: 5)])
        await outbox.flush()
        #expect(submitter.sent == ["id-2"] && outbox.entries.map(\.id) == ["id-1"])
    }

    @Test("a time not in the form this app writes is not old: it is sent, and the node decides")
    func unreadable() async throws {
        let (outbox, submitter, _) = try outbox([decision(1, age: 0, at: "yesterday"), decision(2, age: 0, at: "2026-02-30T00:00:00Z")])
        await outbox.flush()
        #expect(Set(submitter.sent) == ["id-1", "id-2"] && outbox.entries.isEmpty)
    }

    @Test("while the sign-in is gone nothing is looked at: what waits for it is neither sent nor stopped")
    func pausedWaitsUntouched() async throws {
        let (outbox, submitter, _) = try outbox([decision(1, age: 5), decision(2, age: limit + 100)], submitter: Submitter(error: NodeError.sessionExpired))
        await outbox.flush()
        #expect(outbox.needsSignIn && submitter.sent == ["id-1"])
        #expect(outbox.entries.map(\.id) == ["id-1", "id-2"] && outbox.entries.allSatisfy { !$0.isExpired })
    }

    @Test("a file written before a decision could stop for its age is read, and its failure is not an expired one")
    func oldFile() throws {
        let json = #"{"reason":"HTTP 503","isFinal":false}"#
        let failure = try JSONDecoder().decode(PendingDecision.Failure.self, from: Data(json.utf8))
        #expect(failure == .init(reason: "HTTP 503", isFinal: false) && !failure.isExpired)
        var entry = decision(1, age: 0)
        entry.stopForAge()
        #expect(try JSONDecoder().decode(PendingDecision.self, from: JSONEncoder().encode(entry)) == entry)
    }

    @Test("a message is never stopped by this age: it has its own, and a decision is the one that is counted")
    func messagesKeepTheirOwn() {
        let body = MessageBody(id: String(repeating: "a", count: 32), org: "acme", team: "app", to: "lead", text: "Hello", account: "alice", at: "2020-01-01T00:00:00Z")
        let message = PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: now)
        #expect(!message.isPastMaxAge(at: now))
        #expect(decision(1, age: limit + 1).isPastMaxAge(at: now) && !decision(2, age: limit).isPastMaxAge(at: now))
    }
}
