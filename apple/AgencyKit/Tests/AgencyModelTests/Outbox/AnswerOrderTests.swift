import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Takes or refuses each post as scripted, by the envelope's id in the order it is asked; a post with nothing scripted is taken.
private final class OrderSubmitter: DecisionSubmitter, @unchecked Sendable {
    private let lock = NSLock()
    private var failures: [String: [Error]]
    private var seen: [String] = []

    init(_ failures: [String: [Error]] = [:]) { self.failures = failures }

    var sent: [String] { lock.withLock { seen } }

    func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
        try lock.withLock {
            let id = decision.envelope.id
            seen.append(id)
            if let failure = failures[id]?.first {
                failures[id]?.removeFirst()
                throw failure
            }
            return try JSONDecoder().decode(DecisionResult.self, from: Data(#"{"outcome":"queued"}"#.utf8))
        }
    }
}

private final class Clock: @unchecked Sendable {
    private let lock = NSLock()
    private var current = Date(timeIntervalSince1970: 1_800_000_000)
    var now: Date { lock.withLock { current } }
    func advance(_ seconds: TimeInterval) { lock.withLock { current = current.addingTimeInterval(seconds) } }
}

private let busy = NodeError.http(status: 503, message: "busy")
private let refused = NodeError.http(status: 409, message: "the request is closed")

/// The answers to one request are sent in the order written, so that the node has a comment before the decision after it (spec/answer-order).
@MainActor
@Suite("The order of the answers to a request")
struct AnswerOrderTests {
    private let clock = Clock()

    private func kept(_ id: String, request: String = "r-1", kind: DecisionEnvelope.Kind = .answer, isComment: Bool = false) -> PendingDecision {
        let envelope = DecisionEnvelope(
            id: id, kind: kind, org: "acme", team: "app", target: request, text: "ok", choice: isComment ? nil : "a", account: "alice",
            at: Timestamp.string(from: clock.now)
        )
        let signed = SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: "Title", choiceLabel: "Yes")
        return PendingDecision(itemID: "acme:app:\(request)", signed: signed, isComment: isComment, createdAt: clock.now)
    }

    private func outbox(_ entries: [PendingDecision], _ submitter: OrderSubmitter) throws -> DecisionOutbox {
        let storage = MemoryOutboxStorage()
        try storage.save(entries)
        let clock = clock
        return DecisionOutbox(storage: storage, submitter: submitter, now: { clock.now })
    }

    @Test("a decision waits while the comment before it waits for its next try, and goes right after it")
    func waits() async throws {
        let submitter = OrderSubmitter(["comment": [busy]])
        let outbox = try outbox([kept("comment", isComment: true), kept("decision", kind: .judge)], submitter)
        await outbox.flush()
        #expect(submitter.sent == ["comment"])
        let next = try #require(outbox.entries.first?.nextAttemptAt)
        #expect(outbox.retryAt == next && outbox.nextDue == next, "a held entry asks for no wake of its own")
        clock.advance(next.timeIntervalSince(clock.now))
        await outbox.flush()
        #expect(submitter.sent == ["comment", "comment", "decision"])
        #expect(outbox.entries.isEmpty)
    }

    @Test("a held answer that already had a time of its own, as one kept by an earlier version may, sets no wake")
    func heldWithItsOwnTime() async throws {
        var comment = kept("comment", isComment: true)
        var decision = kept("decision")
        comment.recordFailure(reason: "busy", isFinal: false, retryAt: clock.now.addingTimeInterval(30))
        decision.recordFailure(reason: "busy", isFinal: false, retryAt: clock.now.addingTimeInterval(-30))
        let submitter = OrderSubmitter()
        let outbox = try outbox([comment, decision], submitter)
        await outbox.flush()
        #expect(submitter.sent.isEmpty)
        #expect(outbox.retryAt == comment.nextAttemptAt && outbox.nextDue == comment.nextAttemptAt)
    }

    @Test("a refused answer holds nothing: the next goes in the same pass")
    func refusedHoldsNothing() async throws {
        let submitter = OrderSubmitter(["comment": [refused]])
        let outbox = try outbox([kept("comment", isComment: true), kept("decision")], submitter)
        await outbox.flush()
        #expect(submitter.sent == ["comment", "decision"])
        #expect(outbox.entries.map(\.id) == ["comment"])
    }

    @Test("\"Send again\" on a held answer does not send it past the one before")
    func sendAgainStaysHeld() async throws {
        let submitter = OrderSubmitter(["comment": [busy]])
        let outbox = try outbox([kept("comment", isComment: true), kept("decision")], submitter)
        await outbox.flush()
        await outbox.sendAgain("decision")
        #expect(submitter.sent == ["comment"])
    }

    @Test("nothing else waits: another request, and a priority or a new task under the same item")
    func nothingElseWaits() async throws {
        let submitter = OrderSubmitter(["comment": [busy], "priority": [busy]])
        let outbox = try outbox(
            [kept("comment", isComment: true), kept("other", request: "r-2"), kept("priority", request: "T-1", kind: .prioritize),
             kept("after-priority", request: "T-1", kind: .prioritize)],
            submitter)
        await outbox.flush()
        #expect(submitter.sent == ["comment", "other", "priority", "after-priority"])
    }
}
