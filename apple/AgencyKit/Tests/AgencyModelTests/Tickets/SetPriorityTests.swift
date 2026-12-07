@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private final class Source: TicketsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities = ["tickets", "prioritize"]
    private var _asked = 0

    var asked: Int { lock.withLock { _asked } }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }

    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        lock.withLock { _asked += 1 }
        return Fixture.decode(OrgTicketsAnswer.self, "tickets")
    }
}

/// Set when a task has returned, so that a test waits on that event.
private final class Returned: @unchecked Sendable {
    private let lock = NSLock()
    private var isSet = false
    var isMarked: Bool { lock.withLock { isSet } }
    func mark() { lock.withLock { isSet = true } }
}

/// A signing that stays open until `release()`, and no longer: the test waits on this event and not on a length of time. Every signing that is open when it is released ends.
private final class SigningHold: @unchecked Sendable {
    private let lock = NSLock()
    private var isReleased = false
    private var waiting: [CheckedContinuation<Void, Never>] = []

    func wait() async {
        await withCheckedContinuation { continuation in
            lock.lock()
            if isReleased {
                lock.unlock()
                continuation.resume()
            } else {
                waiting.append(continuation)
                lock.unlock()
            }
        }
    }

    func release() {
        lock.lock()
        isReleased = true
        let continuations = waiting
        waiting = []
        lock.unlock()
        continuations.forEach { $0.resume() }
    }
}

/// Signs nothing for real: the envelope of the decision, with a signer and a signature that stand in.
private final class Signer: DeskSigner, @unchecked Sendable {
    private let lock = NSLock()
    private var seen: [PreparedDecision] = []
    var fails: Error?
    /// Keeps a signing open until the test lets it end: Face ID is open for exactly as long as the test needs, whatever the load of the machine.
    var hold: SigningHold?

    var decisions: [PreparedDecision] { lock.withLock { seen } }

    func sign(_ decision: PreparedDecision) async throws -> SignedDecision {
        if let hold { await hold.wait() }
        if let fails { throw fails }
        lock.withLock { seen.append(decision) }
        let id = String(format: "%032x", lock.withLock { seen.count })
        let envelope = decision.envelope(id: id, account: "alice", at: Timestamp.string(from: Date()))
        try envelope.validate()
        return SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: decision.title, choiceLabel: decision.choiceLabel)
    }
}

private final class Submitter: DecisionSubmitter, @unchecked Sendable {
    private let lock = NSLock()
    private var seen: [SignedDecision] = []
    var answer: Result<DecisionResult, Error> = .success(DecisionResult(outcome: .applied, message: nil))

    var sent: [SignedDecision] { lock.withLock { seen } }

    func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
        lock.withLock { seen.append(decision) }
        return try answer.get()
    }
}

@MainActor
@Suite("Setting a ticket's priority")
struct SetPriorityTests {
    private let source = Source()
    private let signer = Signer()
    private let submitter = Submitter()
    private let storage = MemoryOutboxStorage()

    private func outbox() -> DecisionOutbox { DecisionOutbox(storage: storage, submitter: submitter) }

    private func store(_ outbox: DecisionOutbox?, signer: (any DeskSigner)? = nil) -> TicketsStore {
        TicketsStore(source: source, signer: signer ?? self.signer, outbox: outbox, retry: .never)
    }

    /// Every ticket the first org's answer has, with the team that answered for it: epics, their children, and the tickets in no epic.
    private func tickets(_ store: TicketsStore) throws -> [(team: String, ticket: Ticket)] {
        let org = try #require(store.orgs.first)
        let answer = try #require(org.answer)
        return answer.teams.flatMap { team in
            (team.epics.flatMap { [$0.ticket] + $0.children } + team.withoutEpic).map { (team: team.team, ticket: $0) }
        }
    }

    /// The first ticket that has a target to set a priority by, and one that has none.
    private func lines(_ store: TicketsStore) throws -> (settable: TicketLine, unsettable: TicketLine) {
        let org = try #require(store.orgs.first)
        let all = try tickets(store).map { TicketLine(org: org.id, team: $0.team, ticket: $0.ticket) }
        return (try #require(all.first { $0.prioritizeWith != nil }), try #require(all.first { $0.prioritizeWith == nil }))
    }

    @Test("a ticket carries the target the runtime gave and the org team whose runtime answered for it, and none is made up")
    func linesCarryTheirTarget() async throws {
        let store = store(outbox())
        await store.refresh()
        let (settable, unsettable) = try lines(store)
        let ref = try #require(tickets(store).first { $0.ticket.prioritizeWith != nil }).ticket.ref
        #expect(settable.org == "acme" && settable.team == "app" && settable.prioritizeWith == ref)
        #expect(unsettable.prioritizeWith == nil)
    }

    @Test("the owner may pick only when the node lists `prioritize` and this device can sign and keep a decision")
    func canPrioritize() async {
        let both = store(outbox())
        await both.refresh()
        #expect(both.canPrioritize)

        source.set(capabilities: ["tickets"])
        let without = store(outbox())
        await without.refresh()
        #expect(!without.canPrioritize)

        source.set(capabilities: ["tickets", "prioritize"])
        let noOutbox = store(nil)
        await noOutbox.refresh()
        #expect(!noOutbox.canPrioritize)
        let noKey = TicketsStore(source: source, signer: nil, outbox: outbox(), retry: .never)
        await noKey.refresh()
        #expect(!noKey.canPrioritize)
    }

    @Test("a pick is signed for the ticket's own target and its team, kept on the device, sent once, and the screen reads again")
    func pick() async throws {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        let before = source.asked
        await store.setPriority(.low, of: ticket)

        let decision = try #require(signer.decisions.first)
        #expect(decision.answerWith == AnswerWith(kind: .prioritize, target: try #require(ticket.prioritizeWith)))
        #expect(decision.org == "acme" && decision.team == ticket.team && decision.text == "" && decision.choice == "low" && decision.isPriority)
        #expect(decision.choiceLabel == "低" && decision.title == ticket.title)
        await waitUntil { !submitter.sent.isEmpty }
        #expect(submitter.sent.count == 1)
        let sent = try #require(submitter.sent.first)
        #expect(sent.envelope.kind == .prioritize && sent.envelope.choice == "low" && sent.envelope.target == ticket.prioritizeWith)
        await waitUntil { source.asked > before }
        #expect(source.asked > before)
        #expect(store.priorityFailure == nil && store.settingPriority.isEmpty)
    }

    @Test("a kept pick is stamped with the store's own clock")
    func stamped() async throws {
        let outbox = outbox()
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        let at = Date(timeIntervalSince1970: 1_795_521_600)
        let store = TicketsStore(source: source, signer: signer, outbox: outbox, retry: .never, now: { at })
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        #expect(outbox.entries.first?.createdAt == at)
    }

    @Test("clearing is the choice none, and the key of the entry is no request's")
    func clear() async throws {
        let outbox = outbox()
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.clear, of: ticket)
        await waitUntil { outbox.entries.first?.failure != nil }
        let entry = try #require(outbox.entries.first)
        #expect(entry.choice == "none" && entry.kind == "prioritize" && entry.isPriority)
        #expect(entry.itemID == PendingDecision.priorityItemID(org: "acme", team: ticket.team, target: try #require(ticket.prioritizeWith)))
        #expect(entry.itemID.hasPrefix("priority:") && !entry.isComment)
    }

    @Test("a refusal of a pick stops it with the status the node gave, and the tray tells it in the app's words")
    func refusedPick() async throws {
        let outbox = outbox()
        submitter.answer = .failure(NodeError.http(status: 403, message: "only the owner of this team sets a priority"))
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        await waitUntil { outbox.entries.first?.failure != nil }
        let entry = try #require(outbox.entries.first)
        let failure = try #require(entry.failure)
        #expect(failure.isFinal && failure.status == 403)
        #expect(entry.shownReason(of: failure) == "優先度を決められるのは、チームの既定の回答者だけです。")
        // A busy node is tried again, and says nothing of a refusal.
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        await outbox.sendAgain(entry.id)
        #expect(outbox.entries.first?.failure?.isFinal == false && outbox.entries.first?.failure?.status == nil)
    }

    @Test("a second pick of a ticket while its Face ID is open signs nothing")
    func noSecondSignature() async throws {
        let outbox = outbox()
        // A busy node keeps the pick in the outbox, so that what is kept can be counted whenever the background send ends.
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        let hold = SigningHold()
        signer.hold = hold
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        let first = Task { await store.setPriority(.high, of: ticket) }
        await waitUntil { store.settingPriority.contains(ticket.id) }
        #expect(store.settingPriority.contains(ticket.id))
        // The second pick is a task of its own that the test waits for as an event: without the guard it would sign, queue behind the held signing and never return,
        // and the wait then fails after its limit (with the signing released after it) instead of the test hanging.
        let secondReturned = Returned()
        let second = Task {
            await store.setPriority(.low, of: ticket)
            secondReturned.mark()
        }
        await waitUntil { secondReturned.isMarked }
        hold.release()
        await second.value
        await first.value
        #expect(signer.decisions.count == 1 && signer.decisions.first?.choice == "high")
        #expect(outbox.entries.count == 1 && store.settingPriority.isEmpty)
    }

    @Test("the notice of a failed pick goes when the next pick is made, and a pick that is kept leaves none")
    func failureNoticeGoes() async throws {
        let outbox = outbox()
        signer.fails = NodeError.http(status: 500, message: "no key")
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        #expect(store.priorityFailure != nil)
        signer.fails = nil
        await store.setPriority(.high, of: ticket)
        #expect(store.priorityFailure == nil && outbox.entries.count == 1)
    }

    @Test("a decision that cannot be written to the device is not accepted, and the owner is told so in the outbox's words")
    func notKept() async throws {
        let outbox = outbox()
        storage.failsToWrite = true
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        #expect(store.priorityFailure == Ja.Outbox.notKept)
        #expect(outbox.entries.isEmpty && submitter.sent.isEmpty)
    }

    @Test("two teams may give the same target: both picks are kept, each under its own org, team and target")
    func sameTargetTwoTeams() async throws {
        let outbox = outbox()
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store(outbox)
        await store.refresh()
        let ticket = Ticket(ref: "x#1", title: "t", status: .next, prioritizeWith: "x#1")
        let one = TicketLine(org: "acme", team: "app", ticket: ticket)
        let other = TicketLine(org: "acme", team: "site", ticket: ticket)
        await store.setPriority(.high, of: one)
        await store.setPriority(.low, of: other)
        #expect(store.priorityFailure == nil)
        #expect(Set(outbox.entries.map(\.itemID)).count == 2 && outbox.entries.count == 2)
        let ids = [("acme", "app", "x#1"), ("acme", "site", "x#1"), ("acme", "app", "x#2"), ("other", "app", "x#1")].map { PendingDecision.priorityItemID(org: $0.0, team: $0.1, target: $0.2) }
        #expect(Set(ids).count == 4)
    }

    @Test("Face ID names what is signed: a priority is no comment")
    func faceID() {
        let priority = PreparedDecision(priority: .high, target: "app#12", org: "acme", team: "app", title: "Store the key")
        #expect(priority.isPriority && !priority.isComment)
        #expect(Ja.Paper.faceIDReason(priority) == "優先度を決める: Store the key")
    }

    @Test("a ticket without a target is never signed for, and nothing is picked while the node does not take priorities")
    func noTarget() async throws {
        let outbox = outbox()
        let store = store(outbox)
        await store.refresh()
        let (_, bare) = try lines(store)
        await store.setPriority(.high, of: bare)
        #expect(signer.decisions.isEmpty && outbox.entries.isEmpty)

        source.set(capabilities: ["tickets"])
        let closed = self.store(outbox)
        await closed.refresh()
        let (ticket, _) = try lines(closed)
        await closed.setPriority(.high, of: ticket)
        #expect(signer.decisions.isEmpty && outbox.entries.isEmpty)
    }

    @Test("one pick of a ticket is kept at a time, and the second is told so")
    func oneAtATime() async throws {
        let outbox = outbox()
        submitter.answer = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        await waitUntil { !outbox.entries.isEmpty }
        await store.setPriority(.low, of: ticket)
        #expect(store.priorityFailure == Ja.Tickets.alreadyKept)
        #expect(outbox.entries.count == 1 && outbox.entries.first?.choice == "high")
    }

    @Test("a signing that fails says why, keeps nothing and sends nothing")
    func signingFails() async throws {
        let outbox = outbox()
        signer.fails = NodeError.http(status: 500, message: "no key")
        let store = store(outbox)
        await store.refresh()
        let (ticket, _) = try lines(store)
        await store.setPriority(.high, of: ticket)
        #expect(outbox.entries.isEmpty && submitter.sent.isEmpty)
        #expect(store.priorityFailure == Ja.Tickets.notSent && store.settingPriority.isEmpty, "the node's own words are not drawn after the sentence")

        signer.fails = NodeError.sessionExpired
        await store.setPriority(.high, of: ticket)
        #expect(store.needsSignIn && store.priorityFailure == Ja.Outbox.signInEndedUnsent)
    }
}

@Suite("What a priority says in the app's words")
struct PriorityWordsTests {
    @Test("the picks are the envelope's six words")
    func choices() {
        #expect(PriorityChoice.allCases.map(\.rawValue) == DecisionEnvelope.priorityChoices)
        #expect(PriorityChoice.allCases.map(Ja.Tickets.choiceLabel) == ["最優先", "高", "中", "低", "後回し", "優先度なし"])
    }

    @Test("a refusal of a priority is told in words of the app when it has them: 404, 403 and a newer decision")
    func refusals() {
        #expect(Ja.Tickets.refusal(status: 404, reason: "not found") == "このチームは、まだ優先度を受け付けません。")
        #expect(Ja.Tickets.refusal(status: 403, reason: "only the owner of this team sets a priority") == "優先度を決められるのは、チームの既定の回答者だけです。")
        #expect(Ja.Tickets.refusal(status: 400, reason: "a newer decision for this item was already applied") == "このタスクには、より新しい決定がすでに適用されています。")
        #expect(Ja.Tickets.refusal(status: 400, reason: "the team's node runs release 0.2.0, which does not have a ticket's priority being set; it needs an update") == nil)
        #expect(Ja.Tickets.refusal(status: 400, reason: "malformed priority") == nil)
        #expect(Ja.Tickets.refusal(status: 409, reason: "a newer decision for this item was already applied") == nil)
        #expect(Ja.Tickets.refusal(status: nil, reason: "a newer decision for this item was already applied") == nil)
    }

    private func entry(kind: DecisionEnvelope.Kind, status: Int?) -> PendingDecision {
        let envelope = DecisionEnvelope(
            id: String(repeating: "a", count: 32), kind: kind, org: "acme", team: "app", target: "app#12", text: "", choice: kind == .prioritize ? "low" : "a",
            account: "alice", at: "2026-11-24T12:00:00Z"
        )
        var entry = PendingDecision(
            itemID: "k", signed: SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: "t", choiceLabel: "低"),
            isComment: false, createdAt: Date(timeIntervalSince1970: 0)
        )
        entry.failedForTest(PendingDecision.Failure(reason: "only the owner of this team sets a priority", isFinal: true, status: status))
        return entry
    }

    @Test("the tray tells a refused priority in the app's words and a refused answer as the node said it")
    func tray() throws {
        let priority = entry(kind: .prioritize, status: 403)
        let failure = try #require(priority.failure)
        #expect(priority.shownReason(of: failure) == "優先度を決められるのは、チームの既定の回答者だけです。")
        #expect(priority.chosenWords == "優先度: 低")
        let answer = entry(kind: .answer, status: 403)
        #expect(answer.shownReason(of: try #require(answer.failure)) == "only the owner of this team sets a priority")
        #expect(answer.chosenWords == Ja.Recent.chose("低"))
    }

    @Test("the status of a refusal is kept with the entry, and an entry kept before it was has none")
    func statusIsKept() throws {
        let kept = entry(kind: .prioritize, status: 404)
        let data = try JSONEncoder().encode(kept)
        #expect(try JSONDecoder().decode(PendingDecision.self, from: data).failure?.status == 404)
        let old = try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
        var failure = try #require(old["failure"] as? [String: Any])
        failure["status"] = nil
        var without = old
        without["failure"] = failure
        let decoded = try JSONDecoder().decode(PendingDecision.self, from: JSONSerialization.data(withJSONObject: without))
        #expect(decoded.failure == PendingDecision.Failure(reason: "only the owner of this team sets a priority", isFinal: true))
    }

    private func log(_ entry: String) throws -> DecisionEntry {
        let json = #"{"entries":[{"decidedAt":"2026-11-27T10:00:00Z","id":"e1","org":"acme","state":{"kind":"applied"},"team":"app","text":"",\#(entry)}]}"#
        return try #require(JSONDecoder().decode(DecisionLog.self, from: Data(json.utf8)).entries.first)
    }

    @Test("the decision log tells a priority as one, set or cleared, and an answer as the choice")
    func logRow() throws {
        #expect(try log(#""kind":"prioritize","target":"app#12","choice":"low""#).summaryWords == "app#12 の優先度を「低」にしました。")
        #expect(try log(#""kind":"prioritize","target":"app#12","choice":"none""#).summaryWords == "app#12 の優先度を外しました。")
        #expect(try log(#""kind":"prioritize","target":"app#12","choice":"urgent""#).summaryWords == "app#12 の優先度を「urgent」にしました。")
        #expect(try log(#""kind":"prioritize","target":"app#12""#).summaryWords == nil)
        #expect(try log(#""kind":"answer","target":"r-1","choice":"a","choiceLabel":"承認""#).summaryWords == "「承認」を選びました。")
        #expect(try log(#""kind":"answer","target":"r-1""#).summaryWords == nil)
    }

    @Test("the apps say what the web says of a priority: the words are read from the web's Japanese dictionaries")
    func sameWordsAsTheWeb() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let tickets = try String(contentsOf: root.appendingPathComponent("web/src/i18n/ja/tickets.ts"), encoding: .utf8)
        let desk = try String(contentsOf: root.appendingPathComponent("web/src/i18n/ja/desk.ts"), encoding: .utf8)
        func word(_ key: String, in text: String) -> String? {
            guard let range = text.range(of: #"\b"# + key + #": '([^']*)'"#, options: .regularExpression) else { return nil }
            return String(String(text[range]).dropFirst(key.count + 3).dropLast())
        }
        /// A word that is a function of its arguments, in the dictionary's own template, with the arguments put in.
        func template(_ key: String, in text: String, _ arguments: [String: String]) -> String? {
            guard let range = text.range(of: #"\b"# + key + #": \([a-z, ]*\) => `([^`]*)`"#, options: .regularExpression) else { return nil }
            var body = String(String(text[range]).drop { $0 != "`" }.dropFirst().dropLast())
            for (name, value) in arguments { body = body.replacingOccurrences(of: "${\(name)}", with: value) }
            return body
        }
        #expect(word("placeholder", in: tickets) == Ja.Tickets.setPriority + "…")
        #expect(word("none", in: tickets) == Ja.Tickets.choiceLabel(.clear))
        #expect(word("notSent", in: tickets) == Ja.Tickets.notSent)
        let names: [(String, PriorityChoice)] = [("highest", .highest), ("high", .high), ("medium", .medium), ("low", .low), ("deferred", .deferred)]
        for (key, choice) in names { #expect(word(key, in: desk) == Ja.Tickets.choiceLabel(choice), "\(key)") }
        #expect(word("harness", in: desk) == Ja.Tickets.refusal(status: 404, reason: ""))
        #expect(word("owner", in: desk) == Ja.Tickets.refusal(status: 403, reason: ""))
        #expect(word("newer", in: desk) == Ja.Tickets.refusal(status: 400, reason: "a newer decision"))
        #expect(template("prioritySet", in: desk, ["ticket": "A", "priority": "P"]) == Ja.Tickets.loggedSet(ticket: "A", priority: "P"))
        #expect(template("priorityCleared", in: desk, ["ticket": "A"]) == Ja.Tickets.loggedCleared(ticket: "A"))
    }

    @Test("the apps' own sentence for a pick that is still being sent says so")
    func alreadyKept() {
        #expect(Ja.Tickets.alreadyKept == "このタスクの優先度は、まだ送っている途中です。")
    }
}
