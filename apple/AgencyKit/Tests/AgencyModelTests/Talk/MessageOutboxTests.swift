@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("MessageOutbox")
@MainActor
struct MessageOutboxTests {
    private let node = FakeTalkNode(devices: try! deviceList(key: "x"))
    private let clock = TalkClock()

    private func pending(_ number: Int, talkWith: String = "lead") -> PendingMessage {
        let id = String(format: "%032x", number)
        let body = MessageBody(id: id, org: "acme", team: "app", to: talkWith, text: "Message \(number)", account: "alice", at: "2026-11-24T12:00:00Z")
        return PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: clock.now)
    }

    private func outbox(_ storage: MemoryMessageStorage = MemoryMessageStorage()) -> MessageOutbox {
        MessageOutbox(storage: storage, submitter: node, now: { [clock] in clock.now })
    }

    @Test("a kept message is written before anything else, sent as it was signed, and leaves when the node has taken it")
    func keepsSendsAndLeaves() async throws {
        let storage = MemoryMessageStorage()
        let outbox = outbox(storage)
        let message = pending(1)
        try outbox.keep(message)
        #expect(storage.entries.map(\.id) == [message.id] && outbox.decidedItemIDs == [message.itemID])
        await outbox.flush()
        #expect(node.submitted == [message.signed])
        #expect(outbox.entries.isEmpty && storage.entries.isEmpty)
    }

    @Test("it keeps nothing of the desk off the pile: a message's key is its own")
    func ownKey() {
        #expect(pending(1).itemID == "message:acme/app/00000000000000000000000000000001")
    }

    @Test("a node that is busy is tried again with the same signed message, and one that refused for good waits for the owner, who may discard it")
    func retriesAndRefusals() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy")), .failure(NodeError.http(status: 409, message: "only the owner writes"))]
        let outbox = outbox()
        let message = pending(1)
        try outbox.keep(message)
        await outbox.flush()
        #expect(outbox.entries.first?.attempts == 1 && outbox.entries.first?.nextAttemptAt == clock.now.addingTimeInterval(5))
        #expect(!outbox.discard(message.id))
        await outbox.sendAgain(message.id)
        #expect(node.submitted.map(\.message.id) == [message.id, message.id])
        #expect(outbox.failed.map(\.id) == [message.id] && outbox.failed.first?.failure == PendingMessage.Failure(reason: "only the owner writes", isFinal: true))
        #expect(outbox.discard(message.id) && outbox.entries.isEmpty)
    }

    @Test("a message the node refused for good is not sent by a later flush, and is sent once more only when the owner asks")
    func refusedForGoodWaits() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes"))]
        let outbox = outbox()
        let message = pending(1)
        try outbox.keep(message)
        await outbox.flush()
        #expect(outbox.failed.map(\.id) == [message.id] && node.submitted.count == 1)
        clock.advance(3600)
        await outbox.flush()
        await outbox.flush()
        #expect(node.submitted.count == 1, "a flush leaves a refusal that will not change alone")
        await outbox.sendAgain(message.id)
        #expect(node.submitted.map(\.message.id) == [message.id, message.id])
    }

    @Test("a message the node does not take in the hour it is tried for stops with the way to send it again or to discard it, and one tried a second short of the hour goes on")
    func stopsAfterTheHour() async throws {
        #expect(PendingMessage.triedFor == 60 * 60, "the hour of the web's MESSAGE_TRIED_FOR_MS")
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let early = outbox()
        let first = pending(1)
        try early.keep(first)
        clock.advance(PendingMessage.triedFor - 1)
        await early.flush()
        #expect(early.failed.isEmpty && early.entries.first?.failure?.isUnreachable == false && early.entries.first?.nextAttemptAt != nil, "a second short of the hour it is tried again")

        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let late = outbox()
        let second = pending(2)
        try late.keep(second)
        clock.advance(PendingMessage.triedFor)
        await late.flush()
        let stopped = try #require(late.failed.first { $0.id == second.id })
        #expect(stopped.failure?.isUnreachable == true && stopped.isFinallyRefused && stopped.nextAttemptAt == nil && stopped.canDiscard && stopped.canSendAgain)
        let sentBefore = node.submitted.count
        clock.advance(3600)
        await late.flush()
        #expect(node.submitted.count == sentBefore, "a stopped message is not tried again by a flush")
        await late.sendAgain(second.id)
        #expect(late.entries.contains { $0.id == second.id } == false, "sent again, the node takes it")
    }

    @Test("a refusal that will not change keeps its own reason after the hour, and a network that fails stops the same way")
    func hourDoesNotHideARefusal() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes")), .failure(URLError(.notConnectedToInternet))]
        let outbox = outbox()
        let refused = pending(1)
        let offline = pending(2)
        try outbox.keep(refused)
        try outbox.keep(offline)
        clock.advance(PendingMessage.triedFor + 1)
        await outbox.flush()
        let reasons = outbox.failed.reduce(into: [String: PendingMessage.Failure]()) { $0[$1.id] = $1.failure }
        #expect(reasons[refused.id] == PendingMessage.Failure(reason: "only the owner writes", isFinal: true), "a refusal says what the node said")
        #expect(reasons[offline.id]?.isUnreachable == true, "a node that was not reached says so")
    }

    @Test("a message kept before the hour was kept as a field reads back as not stopped for it, and the stop reads back as it was kept")
    func oldFilesRead() throws {
        var kept = pending(1)
        kept.recordFailure(reason: "busy", isFinal: false, retryAt: clock.now)
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let json = try #require(String(data: try encoder.encode(kept), encoding: .utf8))
        #expect(json.contains("\"isUnreachable\":false"))
        let old = try decoder.decode(PendingMessage.self, from: Data(json.replacingOccurrences(of: ",\"isUnreachable\":false", with: "").replacingOccurrences(of: "\"isUnreachable\":false,", with: "").utf8))
        #expect(old == kept && old.failure?.isUnreachable == false)
        kept.stopUnreachable()
        #expect(try decoder.decode(PendingMessage.self, from: try encoder.encode(kept)).failure?.isUnreachable == true)
    }

    @Test("a message that cannot be written to the device is not accepted")
    func notKept() {
        let storage = MemoryMessageStorage()
        storage.failsToWrite = true
        let outbox = outbox(storage)
        #expect(throws: OutboxError.notKept) { try outbox.keep(pending(1)) }
        #expect(outbox.entries.isEmpty)
    }

    @Test("the messages of one conversation are told apart from the others'")
    func perConversation() throws {
        let outbox = outbox()
        try outbox.keep(pending(1))
        try outbox.keep(pending(2, talkWith: "swe-1"))
        #expect(outbox.entries(org: "acme", team: "app", talkWith: "lead").map(\.talkWith) == ["lead"])
        #expect(outbox.entries(org: "acme", team: "app", talkWith: "swe-1").count == 1)
        #expect(outbox.entries(org: "acme", team: "web", talkWith: "lead").isEmpty)
    }

    @Test("what is kept in a file is read back as it was kept, and a file that is not there is nothing kept")
    func fileStorage() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("agency-messages-\(UUID().uuidString)/messages.json")
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        let storage = FileMessageStorage(url: url)
        #expect(try storage.load().isEmpty)
        var failed = pending(2)
        failed.recordFailure(reason: "busy", isFinal: false, retryAt: clock.now.addingTimeInterval(60))
        try storage.save([pending(1), failed])
        let read = try storage.load()
        #expect(read.map(\.id) == [pending(1).id, failed.id])
        #expect(read[1].failure == failed.failure && read[1].attempts == 1 && read[1].nextAttemptAt != nil)
        #expect(read[0].signed == pending(1).signed)
    }

    @Test("a file that exists and cannot be read is an error, never an empty list that the next write would replace")
    func unreadableFile() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("agency-messages-\(UUID().uuidString)/messages.json")
        defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data("not json".utf8).write(to: url)
        #expect(throws: (any Error).self) { try FileMessageStorage(url: url).load() }
    }

    @Test("a kept message holds the signed message once: its words, target and id are the signed ones, and a file read back keeps them scalar for scalar")
    func signedOnce() throws {
        let decomposed = "cafe\u{301}"
        let body = MessageBody(id: String(format: "%032x", 9), org: "acme", team: "app", to: "lead", text: decomposed, account: "alice", at: "2026-11-24T12:00:00Z")
        let pending = PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: clock.now)
        #expect(MessageBody.isIdentical(pending.text, decomposed) && pending.talkWith == "lead" && pending.id == body.id)
        let read = try JSONDecoder().decode(PendingMessage.self, from: JSONEncoder().encode(pending))
        #expect(MessageBody.isIdentical(read.text, decomposed) && read.signed == pending.signed)
        #expect(!MessageBody.isIdentical(read.text, "caf\u{E9}"), "a composed é is another message")
    }
}
