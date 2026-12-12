@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Holds what passes through it until it is let go: the node's answer to a send, or its answer to a read of the conversation.
private final class Gate: @unchecked Sendable {
    private let lock = NSLock()
    private var isOpen = true
    private var waiting: [CheckedContinuation<Void, Never>] = []
    private var _arrived = 0

    /// How many have come to the gate, whether or not they were let through.
    var arrived: Int { lock.withLock { _arrived } }

    func hold() { lock.withLock { isOpen = false } }

    func pass() async {
        lock.withLock { _arrived += 1 }
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let isLetThrough = lock.withLock { () -> Bool in
                if isOpen { return true }
                waiting.append(continuation)
                return false
            }
            if isLetThrough { continuation.resume() }
        }
    }

    func release() {
        let released = lock.withLock { () -> [CheckedContinuation<Void, Never>] in
            isOpen = true
            defer { waiting = [] }
            return waiting
        }
        for continuation in released { continuation.resume() }
    }
}

/// The node's answer to the post of a message, held at a gate.
private struct GatedSubmitter: MessageSubmitter {
    let node: FakeTalkNode
    let gate: Gate

    func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult {
        await gate.pass()
        return try await node.submit(message, org: org, team: team)
    }
}

/// The node's answer to the read of the conversation, held at a gate.
private struct GatedSource: ConversationSource {
    let node: FakeTalkNode
    let gate: Gate

    func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer {
        await gate.pass()
        return try await node.conversation(org: org, team: team, talkWith: talkWith)
    }
}

@Suite("A sent message stays on screen")
@MainActor
struct SentMessageStaysTests {
    private static let words = "Please look at #12"

    /// The owner's key, which answers when the test says Face ID was answered.
    private let faceID: GatedMessageSigner
    private let node: FakeTalkNode
    private let sendGate = Gate()
    private let readGate = Gate()
    private let outbox: MessageOutbox
    private let store: ConversationStore

    init() throws {
        let signer = try CountingMessageSigner()
        let faceID = GatedMessageSigner(inner: signer)
        let node = FakeTalkNode(devices: try deviceList(key: signer.publicKey.string))
        let clock = TalkClock()
        node.now = clock.now
        node.conversationAnswer = .success(Self.conversation(entries: [Self.earlier]))
        let outbox = MessageOutbox(storage: MemoryMessageStorage(), submitter: GatedSubmitter(node: node, gate: sendGate), now: { clock.now })
        self.faceID = faceID
        self.node = node
        self.outbox = outbox
        store = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: GatedSource(node: node, gate: readGate), outbox: outbox,
            signer: DeviceMessageSigner(poster: node, signer: faceID, randomBytes: { (0..<16).map { UInt8($0) } }, clock: { clock.now }),
            drafts: MemoryTalkDrafts(), retry: .never, now: { clock.now }
        )
    }

    private static let earlier = #"{"kind":"message","id":"a0b1c2d3e4f5061728394a5b6c7d8e9f","at":"2026-11-29T12:00:00Z","text":"Delivered","state":"delivered"}"#

    private static func conversation(entries: [String]) -> ConversationAnswer {
        conversationAnswer(
            #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:05:00Z","isAwaitingReply":false,"entries":[\#(entries.joined(separator: ","))]}"#
        )
    }

    /// The words of every entry of the thread, in order: where the owner's message is on the screen, or that it is not.
    private var shown: [String] {
        store.thread.compactMap { entry in
            switch entry.content {
            case .item(.message(_, _, let text, _, _)): text
            case .item(.reply(let reply)): reply.text
            case .item: nil
            case .kept(let pending): pending.text
            }
        }
    }

    @Test("it is in the conversation as soon as it is signed, marked as being sent and with the composer cleared, and stays so until the node's own copy is read and takes its place")
    func staysFromThePressToTheNodesCopy() async throws {
        let (store, outbox, faceID) = (store, outbox, faceID)
        await store.refresh()
        let before = store.thread.count
        store.draft = Self.words
        sendGate.hold()
        let sending = Task { await store.send() }
        // Face ID is asked: the words are still in the composer, and the conversation has nothing of them yet.
        await waitUntil { faceID.arrived > 0 }
        #expect(store.draft == Self.words && store.thread.count == before)
        faceID.release()
        // Signed and kept, the node not yet asked to answer: in the conversation at the end, said to be on its way, and the composer is empty.
        await waitUntil { sendGate.arrived > 0 }
        let last = try #require(store.thread.last)
        guard case .kept(let pending) = last.content else { Issue.record("a message kept here"); return }
        #expect(store.draft.isEmpty && pending.text == Self.words && store.thread.count == before + 1)
        #expect(store.stateLine(of: last) == Ja.Talk.Kept.sending && !last.hasProblem)
        // The node takes it, and the conversation that would hold it is not read yet: it is still there, still on its way, and it is not in the outbox.
        readGate.hold()
        sendGate.release()
        await waitUntil { outbox.entries.isEmpty && readGate.arrived > 1 }
        let taken = try #require(store.thread.last)
        #expect(taken.id == pending.id && shown.last == Self.words && store.thread.count == before + 1, "nothing is lost between the node's answer and the read")
        #expect(store.stateLine(of: taken) == Ja.Talk.Kept.sending && store.pollInterval == ConversationStore.awaitingInterval && outbox.takenItems.count == 1)
        // The node's copy is read: it is the same entry, in the same place, said as the node says it, and the mark is gone.
        let copy = #"{"kind":"message","id":"\#(pending.id)","at":"2026-11-29T12:10:00Z","text":"\#(Self.words)","state":"queued"}"#
        node.conversationAnswer = .success(Self.conversation(entries: [Self.earlier, copy]))
        readGate.release()
        await sending.value
        let replaced = try #require(store.thread.last)
        guard case .item(.message(let id, _, let text, let state, _)) = replaced.content else { Issue.record("the node's copy"); return }
        #expect(id == pending.id && replaced.id == taken.id && text == Self.words && state == .queued)
        #expect(store.stateLine(of: replaced) == Ja.Talk.Message.queued("Lead") && store.keptMessages.isEmpty && store.thread.count == before + 1)
        #expect(outbox.takenItems.isEmpty, "the outbox lets go of what the conversation holds")
        #expect(shown.filter { $0 == Self.words }.count == 1)
    }

    @Test("a message that did not go stays in the conversation with why, and discarding it gives the words back to the composer")
    func failureKeepsTheWords() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes"))]
        faceID.release()
        await store.refresh()
        let before = store.thread.count
        store.draft = Self.words
        await store.send()
        let last = try #require(store.thread.last)
        guard case .kept(let pending) = last.content else { Issue.record("a message kept here"); return }
        #expect(store.draft.isEmpty && pending.text == Self.words && store.thread.count == before + 1)
        #expect(store.stateLine(of: last) == Ja.Talk.Kept.failed("only the owner writes") && last.hasProblem)
        // It is still there after the conversation is read again.
        await store.refresh()
        #expect(shown.last == Self.words)
        #expect(store.discard(pending.id) && store.draft == Self.words && store.thread.count == before)
    }
}
