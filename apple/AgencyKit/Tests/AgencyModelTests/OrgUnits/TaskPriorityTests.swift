@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private final class Source: TicketsSource, @unchecked Sendable {
    var capabilities = ["tickets", "prioritize"]
    var aboutFails = false

    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func about() async throws -> About {
        if aboutFails { throw NodeError.http(status: 503, message: nil) }
        return About(capabilities: capabilities)
    }
    func orgTickets(org: String) async throws -> OrgTicketsAnswer { Fixture.decode(OrgTicketsAnswer.self, "tickets") }
}

private final class Signer: DeskSigner, @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    private var labels: [String?] = []
    var fails: Error?
    var signed: Int { lock.withLock { count } }
    /// What the owner chose, as each signed decision says it.
    var choiceLabels: [String?] { lock.withLock { labels } }

    func sign(_ decision: PreparedDecision) async throws -> SignedDecision {
        if let fails { throw fails }
        let number = lock.withLock { () -> Int in count += 1; labels.append(decision.choiceLabel); return count }
        let envelope = decision.envelope(id: String(format: "%032x", number), account: "alice", at: Timestamp.string(from: Date()))
        try envelope.validate()
        return SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: decision.title, choiceLabel: decision.choiceLabel)
    }
}

private final class Submitter: DecisionSubmitter, @unchecked Sendable {
    /// How long the node takes to answer: a decision is being sent for that long.
    var delay: Duration?
    var answer: Result<DecisionResult, Error> = .failure(NodeError.http(status: 503, message: "busy"))
    func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
        if let delay { try await Task.sleep(for: delay) }
        return try answer.get()
    }
}

@MainActor
@Suite("The priority of a task in its detail")
struct TaskPriorityTests {
    private let source = Source()
    private let signer = Signer()
    private let submitter = Submitter()

    private func store(outbox: Bool = true) -> TicketsStore {
        TicketsStore(source: source, signer: signer, outbox: outbox ? DecisionOutbox(storage: MemoryOutboxStorage(), submitter: submitter) : nil, retry: .never)
    }

    private func tasks() -> (settable: UnitTask, unsettable: UnitTask) {
        let all = UnitTaskItems.items(of: Fixture.decode(OrgTicketsAnswer.self, "tickets").teams).tasks
        return (all.first { $0.ticket.prioritizeWith != nil }!, all.first { $0.ticket.prioritizeWith == nil }!)
    }

    @Test("a task with no place for a priority cannot be changed, and is known not to be; one that has a place is chosen from only once the node's `about` says it takes priorities")
    func availability() async {
        let (settable, unsettable) = tasks()
        let unread = store()
        #expect(unread.priorityAvailability(of: unsettable) == .cannotChange, "no place for it: known without reading anything")
        #expect(unread.priorityAvailability(of: settable) == .unknown, "not read yet: nothing is claimed")
        await unread.refresh()
        #expect(unread.priorityAvailability(of: settable) == .choosable)
        source.capabilities = ["tickets"]
        let lacks = store()
        await lacks.refresh()
        #expect(lacks.priorityAvailability(of: settable) == .cannotChange)
    }

    @Test("an `about` that could not be read claims nothing, and a store that cannot keep a decision offers none")
    func notKnown() async {
        let (settable, _) = tasks()
        source.aboutFails = true
        let unreadable = store()
        await unreadable.refresh()
        #expect(unreadable.priorityAvailability(of: settable) == .unknown)
        source.aboutFails = false
        let noOutbox = store(outbox: false)
        await noOutbox.refresh()
        #expect(noOutbox.priorityAvailability(of: settable) == .unknown)
    }

    @Test("the five choices of the detail, and the one the row already shows is not decided again")
    func choices() async throws {
        #expect(PriorityChoice.inDetail.map { Ja.UnitTasks.priority($0.priority) } == ["最優先", "高", "中", "低", "後回し"])
        let store = store()
        await store.refresh()
        let (settable, _) = tasks()
        let current = settable.ticket.effectivePriority
        let same = try #require(PriorityChoice.inDetail.first { $0.priority == current })
        await store.setPriority(same, of: settable, in: "acme")
        #expect(signer.signed == 0, "the value the row already has signs nothing")
        let other = try #require(PriorityChoice.inDetail.first { $0.priority != current })
        await store.setPriority(other, of: settable, in: "acme")
        #expect(signer.signed == 1)
    }

    @Test("clearing a priority signs one decision, which says it clears; the entry is not among the five")
    func clearing() async {
        #expect(!PriorityChoice.inDetail.contains(.clear))
        let store = store()
        await store.refresh()
        let (settable, _) = tasks()
        await store.setPriority(.clear, of: settable, in: "acme")
        #expect(signer.signed == 1)
        #expect(signer.choiceLabels == [Ja.Tickets.choiceLabel(.clear)])
    }

    @Test("while the decision is kept the row says so: waiting for its next try is not sending, a refusal for good is the one failure sentence, and nothing is said once the node took it")
    func keptLine() async throws {
        let outbox = DecisionOutbox(storage: MemoryOutboxStorage(), submitter: submitter)
        let store = TicketsStore(source: source, signer: signer, outbox: outbox, retry: .never)
        await store.refresh()
        let (settable, other) = tasks()
        let now = Date()
        #expect(store.keptPriorityLine(of: settable, in: "acme", now: now) == nil)
        let choice = try #require(PriorityChoice.inDetail.first { $0.priority != settable.ticket.effectivePriority })
        await store.setPriority(choice, of: settable, in: "acme")
        for _ in 0..<300 where outbox.entries.first?.failure == nil { try await Task.sleep(for: .milliseconds(10)) }
        let entry = try #require(outbox.entries.first)
        #expect(entry.failure?.isFinal == false)
        let waiting = try #require(store.keptPriorityLine(of: settable, in: "acme", now: entry.nextAttemptAt.map { $0.addingTimeInterval(-90) } ?? now))
        #expect(waiting.hasPrefix("まだ送れていません。") && waiting != Ja.Outbox.sending)
        #expect(store.keptPriorityLine(of: other, in: "acme", now: now) == nil, "another task has no line")
        submitter.answer = .failure(NodeError.http(status: 403, message: "not yours"))
        await outbox.sendAgain(entry.id)
        #expect(store.keptPriorityLine(of: settable, in: "acme", now: now) == Ja.Tickets.notSent, "no reason after the sentence")
        submitter.answer = .success(DecisionResult(outcome: .applied, message: nil))
        await outbox.sendAgain(entry.id)
        #expect(store.keptPriorityLine(of: settable, in: "acme", now: now) == nil, "the node took it: the entry and the line go together")
    }

    @Test("while the decision is really being sent the row says 送信中…, and it is the only time it does")
    func sendingLine() async throws {
        submitter.delay = .seconds(5)
        let outbox = DecisionOutbox(storage: MemoryOutboxStorage(), submitter: submitter)
        let store = TicketsStore(source: source, signer: signer, outbox: outbox, retry: .never)
        await store.refresh()
        let (settable, _) = tasks()
        let choice = try #require(PriorityChoice.inDetail.first { $0.priority != settable.ticket.effectivePriority })
        await store.setPriority(choice, of: settable, in: "acme")
        for _ in 0..<300 where outbox.sending.isEmpty { try await Task.sleep(for: .milliseconds(10)) }
        #expect(!outbox.sending.isEmpty)
        #expect(store.keptPriorityLine(of: settable, in: "acme", now: Date()) == Ja.Outbox.sending)
    }

    @Test("a failure of a pick is told under that task only, in the app's own words: no key says why, any other failure is the sentence without a reason")
    func failure() async throws {
        let store = store()
        await store.refresh()
        let (settable, other) = tasks()
        let choice = try #require(PriorityChoice.inDetail.first { $0.priority != settable.ticket.effectivePriority })
        signer.fails = CannotSignError(message: "このアプリの鍵を使えません")
        await store.setPriority(choice, of: settable, in: "acme")
        #expect(store.priorityFailure(of: settable) == "このアプリの鍵を使えません" && store.priorityFailure(of: other) == nil)
        signer.fails = NodeError.http(status: 500, message: "the node's own words")
        await store.setPriority(choice, of: settable, in: "acme")
        #expect(store.priorityFailure(of: settable) == Ja.Tickets.notSent)
    }
}
