@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private final class Source: TicketsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities = ["tickets", "createTicket"]
    private var reads = 0

    var asked: Int { lock.withLock { reads } }
    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func about() async throws -> About { lock.withLock { About(capabilities: capabilities) } }
    func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        lock.withLock { reads += 1 }
        return Fixture.decode(OrgTicketsAnswer.self, "tickets")
    }
}

/// Signs nothing for real: the envelope of the decision, with a signer and a signature that stand in, and a fresh id for each.
private final class Signer: DeskSigner, @unchecked Sendable {
    private let lock = NSLock()
    private var seen: [PreparedDecision] = []
    var fails: Error?

    var decisions: [PreparedDecision] { lock.withLock { seen } }

    func sign(_ decision: PreparedDecision) async throws -> SignedDecision {
        if let fails { throw fails }
        let id = String(format: "%032x", lock.withLock { seen.append(decision); return seen.count })
        let envelope = decision.envelope(id: id, account: "alice", at: Timestamp.string(from: Date()))
        try envelope.validate()
        return SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: decision.title, choiceLabel: decision.choiceLabel)
    }
}

private final class Submitter: DecisionSubmitter, @unchecked Sendable {
    private let lock = NSLock()
    private var seen: [SignedDecision] = []
    private var waiting: [CheckedContinuation<Void, Never>] = []
    private var holds = false
    var sent: [SignedDecision] { lock.withLock { seen } }

    /// From now on a submit waits until `release()`: the entries it is sending stay kept, so that a test reads them and not what a flush that is running beside it has already taken out.
    func hold() { lock.withLock { holds = true } }

    func release() {
        let resumed = lock.withLock { () -> [CheckedContinuation<Void, Never>] in
            holds = false
            defer { waiting = [] }
            return waiting
        }
        resumed.forEach { $0.resume() }
    }

    func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
        lock.withLock { seen.append(decision) }
        if lock.withLock({ holds }) {
            await withCheckedContinuation { continuation in
                // A release that came while this was being set up lets it go at once.
                let isHeld = lock.withLock { () -> Bool in
                    guard holds else { return false }
                    waiting.append(continuation)
                    return true
                }
                if !isHeld { continuation.resume() }
            }
        }
        return DecisionResult(outcome: .applied, message: nil)
    }
}

@MainActor
@Suite("Asking for a new task")
struct NewTaskCreateTests {
    private let source = Source()
    private let signer = Signer()
    private let submitter = Submitter()
    private let place = NewTask.Place(target: "app#1", project: "Forms")

    private func outbox() -> DecisionOutbox { DecisionOutbox(storage: MemoryOutboxStorage(), submitter: submitter) }

    private func store(_ outbox: DecisionOutbox?, signer: (any DeskSigner)? = nil) -> TicketsStore {
        TicketsStore(source: source, signer: signer ?? self.signer, outbox: outbox, retry: .never)
    }

    @Test("the owner may ask only when the node lists `createTicket` and this device can sign and keep a decision")
    func canCreate() async {
        let both = store(outbox())
        #expect(!both.canCreate, "nothing is known before the node has answered")
        await both.refresh()
        #expect(both.canCreate)

        source.set(capabilities: ["tickets", "prioritize"])
        let without = store(outbox())
        await without.refresh()
        #expect(!without.canCreate)

        source.set(capabilities: ["tickets", "createTicket"])
        let noOutbox = store(nil)
        await noOutbox.refresh()
        #expect(!noOutbox.canCreate)
        let noKey = TicketsStore(source: source, signer: nil, outbox: outbox(), retry: .never)
        await noKey.refresh()
        #expect(!noKey.canCreate)
    }

    @Test("a request is signed for the place and kept as a decision of its own, and the node is told from the outbox")
    func kept() async throws {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()
        let outcome = await store.createTicket(title: "  Fix the link ", priority: .high, at: place, org: "acme", team: "app")
        #expect(outcome == .kept)
        let decision = try #require(signer.decisions.first)
        #expect(decision.isNewTicket && decision.answerWith.target == "app#1" && decision.text == "Fix the link" && decision.choice == "high")
        let entry = try #require(outbox.entries.first)
        #expect(entry.isNewTicket && !entry.isPriority && !entry.isComment)
        #expect(entry.itemID == "newTicket:acme/app/\(entry.id)", "one key for each envelope, so two tasks of one title are two entries")
        #expect(entry.org == "acme" && entry.team == "app" && entry.target == "app#1" && entry.text == "Fix the link" && entry.choice == "high")
        let before = source.asked
        await waitUntil { !submitter.sent.isEmpty && outbox.entries.isEmpty && source.asked > before }
        #expect(submitter.sent.map(\.envelope.kind) == [.createTicket], "the node is told from the outbox, and the tickets are read again after")
    }

    @Test("two requests of one title are two tasks, each its own entry, and the tickets are read again")
    func twice() async {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()
        _ = await store.createTicket(title: "Same", priority: nil, at: place, org: "acme", team: "app")
        _ = await store.createTicket(title: "Same", priority: nil, at: place, org: "acme", team: "app")
        #expect(signer.decisions.count == 2)
        await waitUntil { submitter.sent.count == 2 && outbox.entries.isEmpty }
        #expect(Set(submitter.sent.map(\.envelope.id)).count == 2)
    }

    @Test("nothing is signed, kept or said when it cannot be asked")
    func cannot() async {
        let outbox = outbox()
        let store = store(outbox)
        let before = await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app")
        #expect(before == .failed(Ja.NewTask.notSent) && signer.decisions.isEmpty && outbox.entries.isEmpty)
    }

    @Test("a cancelled confirmation says nothing and keeps nothing; a lock, a missing key, a sign-in that ended and anything else say what they are")
    func failures() async {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()

        signer.fails = SigningFailure.cancelled
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .cancelled)
        signer.fails = SigningFailure.biometryLocked(.faceID, .iPhone)
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .failed(Ja.Failure.biometryLocked(biometry: "Face ID", device: "iPhone")))
        signer.fails = SigningFailure.other
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .failed(Ja.Failure.couldNotSign))
        signer.fails = CannotSignError(message: "This phone has no key.")
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .failed("This phone has no key."))
        signer.fails = NodeError.http(status: 500, message: "no key")
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .failed(Ja.NewTask.notSent), "the node's own words are not drawn after the sentence")
        signer.fails = NodeError.sessionExpired
        #expect(await store.createTicket(title: "T", priority: nil, at: place, org: "acme", team: "app") == .failed(Ja.Outbox.signInEndedUnsent))
        #expect(store.needsSignIn && outbox.entries.isEmpty && submitter.sent.isEmpty)
    }

    @Test("the tray says what a new task asks for, and a refusal in the web's words; another request keeps what the node said")
    func trayWords() async throws {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()
        // Each ask starts a flush beside the test; held, it does not take the entries out before they are read.
        submitter.hold()
        defer { submitter.release() }
        _ = await store.createTicket(title: "T", priority: .low, at: place, org: "acme", team: "app")
        _ = await store.createTicket(title: "U", priority: nil, at: place, org: "acme", team: "app")
        let entries = outbox.entries
        #expect(entries[0].chosenWords == "新しいタスク、優先度「低」。" && entries[1].chosenWords == "新しいタスク。")
        func failure(_ status: Int?) -> PendingDecision.Failure { PendingDecision.Failure(reason: "the node's words", isFinal: true, status: status) }
        #expect(entries[0].shownReason(of: failure(404)) == "このチームのボードは、ここからはタスクを受け付けません。")
        #expect(entries[0].shownReason(of: failure(403)) == "このタスクを作れるのは、このチームの既定の回答者だけです。")
        #expect(entries[0].shownReason(of: failure(400)) == "the node's words" && entries[0].shownReason(of: failure(nil)) == "the node's words")
        #expect(entries[0].shownReason(of: PendingDecision.Failure(reason: "x", isFinal: true, isExpired: true)).isEmpty)
    }

    private func log(_ entry: String) throws -> DecisionEntry {
        let json = #"{"entries":[{"decidedAt":"2026-11-27T10:00:00Z","id":"e1","org":"acme","state":{"kind":"applied"},"team":"app","text":"Fix the link",\#(entry)}]}"#
        return try #require(JSONDecoder().decode(DecisionLog.self, from: Data(json.utf8)).entries.first)
    }

    @Test("the decision log tells a new task as one, with its priority when it has one, never as an answer")
    func logRow() throws {
        #expect(try log(#""kind":"createTicket","target":"app#1","choice":"high""#).summaryWords == "新しいタスク、優先度「高」。")
        #expect(try log(#""kind":"createTicket","target":"app#1""#).summaryWords == "新しいタスク。")
        #expect(try log(#""kind":"createTicket","target":"app#1","choice":"urgent""#).summaryWords == "新しいタスク。", "a word this app does not know is no priority it can say")
    }

    @Test("Face ID says what it is for: the new task and its title")
    func faceID() {
        let decision = PreparedDecision(newTicketAt: "app", title: "Fix the link", priority: nil, org: "acme", team: "app")
        #expect(Ja.Paper.faceIDReason(decision) == "タスクを作る: Fix the link")
    }
}
