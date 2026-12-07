@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("ConversationStore")
@MainActor
struct ConversationStoreTests {
    private let signer: CountingMessageSigner
    private let node: FakeTalkNode
    private let clock = TalkClock()
    private let storage = MemoryMessageStorage()
    private let drafts = MemoryTalkDrafts()
    private let sample = conversationAnswer(String(decoding: talkSample("conversation.client"), as: UTF8.self))

    init() throws {
        signer = try CountingMessageSigner()
        node = FakeTalkNode(devices: try deviceList(key: signer.publicKey.string))
        node.now = clock.now
        node.conversationAnswer = .success(sample)
    }

    private func store(
        signed: Bool = true, key: (any DeviceSigner)? = nil, drafts: (any TalkDraftStorage)? = nil, talkWith: String = "lead", idSeed: UInt8 = 0, ownDevice: Ja.Talk.Refusal.Device = .iPhone
    ) -> ConversationStore {
        let outbox = MessageOutbox(storage: storage, submitter: node, now: { [clock] in clock.now })
        return ConversationStore(
            org: "acme", team: "app", talkWith: talkWith, agentLabel: "Lead", source: node, outbox: outbox,
            signer: signed ? DeviceMessageSigner(poster: node, signer: key ?? signer, randomBytes: { (0..<16).map { UInt8($0) &+ idSeed } }, clock: { [clock] in clock.now }) : nil,
            drafts: drafts ?? self.drafts, retry: .never, ownDevice: ownDevice, now: { [clock] in clock.now }
        )
    }

    @Test("it reads the whole conversation and is not read until then")
    func reads() async {
        let store = store()
        #expect(store.answer == nil && store.read == .loading && store.thread.isEmpty)
        await store.refresh()
        #expect(store.read.whole != nil && store.thread.count == 6 && store.label == "Lead" && !store.isStale)
    }

    @Test("a conversation the node has not read yet is being read, which is not empty")
    func beingRead() async {
        node.conversationAnswer = .success(conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"entries":[]}"#))
        let store = store()
        await store.refresh()
        #expect(store.isBeingRead && store.thread.isEmpty)
    }

    @Test("a failed first read has the failure to show, and a failed later read keeps what was read and says it is stale")
    func failures() async {
        node.conversationAnswer = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store()
        await store.refresh()
        #expect(store.unreadableReason == "busy" && store.thread.isEmpty)
        node.conversationAnswer = .success(sample)
        await store.refresh()
        node.conversationAnswer = .failure(NodeError.http(status: 503, message: "down"))
        await store.refresh()
        #expect(store.isStale && store.unreadableReason == nil && store.thread.count == 6)
        node.conversationAnswer = .success(sample)
        await store.refresh()
        #expect(!store.isStale)
    }

    @Test("it is read again soon while a reply is awaited or a message is kept here, and less often when quiet")
    func polling() async throws {
        node.conversationAnswer = .success(conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":false,"entries":[]}"#))
        let store = store()
        await store.refresh()
        #expect(store.pollInterval == ConversationStore.quietInterval)
        node.conversationAnswer = .success(sample)
        await store.refresh()
        #expect(store.pollInterval == ConversationStore.awaitingInterval)
        // A message kept here that the node has not taken is awaited too, though the conversation says nothing is.
        node.conversationAnswer = .success(conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":false,"entries":[]}"#))
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        await store.refresh()
        store.draft = "Hello"
        await store.send()
        #expect(store.keptMessages.count == 1 && store.pollInterval == ConversationStore.awaitingInterval)
    }

    @Test("the words of a message that the node holds are the node's state in the glossary's words, and no reply after a day is said in words")
    func stateLines() async {
        let store = store()
        await store.refresh()
        let lines = store.thread.compactMap { store.stateLine(of: $0) }
        // A delivered message says nothing: it shows as written.
        #expect(lines == [Ja.Talk.Message.queued("Lead")], "a message the node refused or let expire has a refusal line, not a state line")
        let refusals = store.thread.compactMap { store.refusalLine(of: $0) }
        // The sample's refusal is a near miss of the node's sentence for a key, so it is the team node's own: the node repeats whole sentences only.
        #expect(refusals.map(\.sentence) == ["チームのノードが受け付けませんでした。", "エージェントが受け取る前に、期限が切れました。"])
        #expect(refusals.map(\.refusal) == [.node, .expired] && refusals.map(\.messageID) == ["00112233445566778899aabbccddeeff", "ffeeddccbbaa99887766554433221100"])
        // Only a message that did not get through for good is a problem: one that waits is not, nor a delivered one or a reply.
        #expect(store.thread.map(\.hasProblem).prefix(4) == [true, false, true, false] && store.thread.filter(\.hasProblem).count == 2)
        // The delivered message of the sample is answered by a reply, so it says nothing of no reply however old it is.
        clock.advance(3 * 86_400)
        #expect(store.stateLine(of: store.thread[3]) == nil)
        let unanswered = conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":true,"entries":[{"kind":"message","id":"a0b1c2d3e4f5061728394a5b6c7d8e9f","at":"2026-11-25T12:00:00Z","text":"Still there?","state":"delivered"}]}"#)
        node.conversationAnswer = .success(unanswered)
        await store.refresh()
        #expect(store.stateLine(of: store.thread[0]) == Ja.Talk.noReplyYet)
        // A delivered message that has waited less than a day for a reply says nothing of it: waiting is not a failure.
        let young = conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":true,"entries":[{"kind":"message","id":"a0b1c2d3e4f5061728394a5b6c7d8e9f","at":"2026-12-02T12:00:00Z","text":"Still there?","state":"delivered"}]}"#)
        node.conversationAnswer = .success(young)
        await store.refresh()
        #expect(store.stateLine(of: store.thread[0]) == nil)
    }

    private func answer(state: String? = nil, awaiting: Bool = false, messages: Int, queued: Bool = false) -> ConversationAnswer {
        let entries = (0..<messages).map { number in
            let id = String(format: "%032x", number + 1)
            let state = queued ? "queued" : "delivered"
            return #"{"kind":"message","id":"\#(id)","at":"2026-12-02T12:\#(String(format: "%02d", number)):00Z","text":"Entry \#(number)","state":"\#(state)"}"#
        }
        let stateField = state.map { #""state":"\#($0)","# } ?? ""
        return conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead",\#(stateField)"readAt":"2026-12-02T13:00:00Z","isAwaitingReply":\#(awaiting),"entries":[\#(entries.joined(separator: ","))]}"#)
    }

    @Test("the ring of the agent's face is the state the team gives; a state it does not give, or one this app does not know, is no ring and never idle")
    func presenceOfTheAgent() async {
        let store = store()
        #expect(store.presence == nil, "nothing is read yet")
        for (state, ring) in [("working", Presence.working), ("idle", .idle), ("away", .away)] {
            node.conversationAnswer = .success(answer(state: state, messages: 1))
            await store.refresh()
            #expect(store.presence == ring)
        }
        for state in [nil, "unknown", "a-new-state"] {
            node.conversationAnswer = .success(answer(state: state, messages: 1))
            await store.refresh()
            #expect(store.presence == nil, "\(state ?? "no state") is no ring")
        }
    }

    @Test("a message waiting for an agent that is not running says that it expires, and one for a running agent does not")
    func queuedForAnAwayAgent() async {
        let store = store()
        node.conversationAnswer = .success(answer(state: "working", messages: 1, queued: true))
        await store.refresh()
        #expect(store.stateLine(of: store.thread[0]) == Ja.Talk.Message.queued("Lead"))
        node.conversationAnswer = .success(answer(state: "away", messages: 1, queued: true))
        await store.refresh()
        #expect(store.stateLine(of: store.thread[0]) == Ja.Talk.Message.queuedAway("Lead"))
        node.conversationAnswer = .success(answer(messages: 1, queued: true))
        await store.refresh()
        #expect(store.stateLine(of: store.thread[0]) == Ja.Talk.Message.queued("Lead"), "a state the node did not give is not taken for away")
    }

    @Test("the composer counts the words against the limit only from nine tenths of it")
    func countNearTheLimit() {
        let store = store()
        let from = ConversationStore.characterLimit * 9 / 10
        store.draft = String(repeating: "a", count: from - 1)
        #expect(!store.isNearCharacterLimit, "just under the line says nothing")
        store.draft = String(repeating: "a", count: from)
        #expect(store.isNearCharacterLimit)
        store.draft = ""
        #expect(!store.isNearCharacterLimit)
    }

    @Test("a long conversation shows its newest eight, folds the rest above them, and unfolds on request, newest last")
    func fold() async {
        let store = store()
        node.conversationAnswer = .success(answer(messages: 8))
        await store.refresh()
        #expect(store.hiddenCount == 0 && store.shownThread.count == 8, "eight entries are all shown")
        node.conversationAnswer = .success(answer(messages: 20))
        await store.refresh()
        #expect(store.hiddenCount == 12 && store.shownThread.count == 8)
        #expect(store.shownThread.map(\.id) == Array(store.thread.map(\.id).suffix(8)), "the newest are the ones shown, the newest last")
        #expect(store.shownThread.last?.id == store.thread.last?.id)
        store.showAll()
        #expect(store.hiddenCount == 0 && store.shownThread == store.thread)
        node.conversationAnswer = .success(answer(messages: 25))
        await store.refresh()
        #expect(store.hiddenCount == 0, "once the whole conversation was asked for, a reply that comes does not fold it again")
    }

    @Test("a message kept here counts with the entries and is among the newest shown")
    func foldCountsKept() async {
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let store = store()
        node.conversationAnswer = .success(answer(messages: 8))
        await store.refresh()
        store.draft = "Stop the deploy"
        await store.send()
        #expect(store.thread.count == 9 && store.hiddenCount == 1)
        #expect(store.shownThread.last?.id == store.thread.last?.id && store.shownThread.count == 8)
    }

    @Test("the line above the box says the agent's reply is awaited only while the node says so")
    func waiting() async {
        let store = store()
        node.conversationAnswer = .success(answer(awaiting: true, messages: 1))
        await store.refresh()
        #expect(store.waitingLine == Ja.Talk.waitingFor("Lead"))
        node.conversationAnswer = .success(answer(awaiting: false, messages: 1))
        await store.refresh()
        #expect(store.waitingLine == nil)
    }

    @Test("what is written is signed, kept, sent as signed, and the composer is emptied; the node's state then shows in the conversation")
    func sends() async {
        let store = store()
        await store.refresh()
        store.draft = "  Please look at #12  "
        #expect(store.canSend)
        node.conversationAnswer = .success(conversationAnswer(String(decoding: talkSample("conversation.client"), as: UTF8.self)))
        await store.send()
        #expect(store.draft.isEmpty && store.sendFailure == nil && !store.isSigning)
        #expect(node.submitted.count == 1 && node.submitted[0].message.text == "Please look at #12" && node.submitted[0].message.to == "lead")
        #expect(storage.entries.isEmpty, "the node took it")
        #expect(signer.reasons == [Ja.Talk.faceIDReason(agent: "Lead")])
    }

    @Test("a cancelled confirmation says nothing and keeps the words; a locked Face ID says what to do; another failure says it in the app's words")
    func signingFails() async {
        for (failure, said) in [
            (SigningFailure.cancelled, String?.none),
            (.biometryLocked(.faceID, .iPad), Ja.Failure.biometryLocked(biometry: "Face ID", device: "iPad")),
            (.other, Ja.Failure.couldNotSign),
        ] {
            let store = store(key: FailingMessageSigner(inner: signer, failure: failure))
            await store.refresh()
            store.draft = "Please look at #12"
            await store.send()
            #expect(store.sendFailure == said, "\(failure)")
            #expect(store.draft == "Please look at #12" && !store.isSigning && store.canSend && node.submitted.isEmpty, "the words stay and the send is back (\(failure))")
        }
    }

    @Test("a message that could not be signed because the sign-in ended keeps the words, keeps nothing to send, and does not promise a send")
    func signInEndedBeforeSigning() async {
        let store = store()
        await store.refresh()
        store.draft = "Please look at #12"
        node.readFailure = NodeError.sessionExpired
        await store.send()
        #expect(store.sendFailure == Ja.Talk.Composer.signInEnded && store.needsSignIn)
        #expect(store.draft == "Please look at #12" && node.submitted.isEmpty && storage.entries.isEmpty && store.keptMessages.isEmpty, "the words stay and nothing is kept")
    }

    @Test("a message the node did not take stays after the conversation with where it stands, and is sent again as signed")
    func keptMessage() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let store = store()
        await store.refresh()
        store.draft = "Stop the deploy"
        await store.send()
        let last = try #require(store.thread.last)
        guard case .kept(let pending) = last.content else { Issue.record("a kept message"); return }
        #expect(pending.text == "Stop the deploy" && store.thread.count == 7)
        #expect(store.stateLine(of: last) == Ja.Talk.Kept.retrying(nextInSeconds: 5))
        #expect(!last.hasProblem, "a kept message that is tried again is waiting, not refused")
        #expect(store.pollInterval == ConversationStore.awaitingInterval)
        await store.sendAgain(pending.id)
        #expect(node.submitted.map(\.message.id) == [pending.id, pending.id] && storage.entries.isEmpty)
    }

    @Test("once the node holds a kept message it is shown from the conversation, and not a second time from the outbox")
    func notTwice() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 503, message: "busy"))]
        let store = store()
        await store.refresh()
        store.draft = "Hello"
        await store.send()
        let pending = try #require(store.keptMessages.first)
        let held = #"{"kind":"message","id":"\#(pending.id)","at":"2026-11-29T12:10:00Z","text":"Hello","state":"queued"}"#
        node.conversationAnswer = .success(conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":true,"entries":[\#(held)]}"#))
        await store.refresh()
        #expect(store.keptMessages.isEmpty && store.thread.count == 1)
    }

    private func refusedConversation(reason: String?) -> ConversationAnswer {
        let said = reason.map { #","reason":"\#($0)""# } ?? ""
        return conversationAnswer(
            #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":false,"entries":[{"kind":"message","id":"00112233445566778899aabbccddeeff","at":"2026-11-29T08:00:00Z","text":"Who is on call?","state":"refused"\#(said)},{"kind":"message","id":"a0b1c2d3e4f5061728394a5b6c7d8e9f","at":"2026-11-29T12:00:00Z","text":"Delivered","state":"delivered"},{"kind":"message","id":"0123456789abcdef0123456789abcdef","at":"2026-11-29T12:05:00Z","text":"Waiting","state":"queued"}]}"#
        )
    }

    @Test("a refused message says its cause in one sentence of the glossary's, whatever the node repeated, and a message that is not refused has none", arguments: [
        ("this team takes no messages now", MessageRefusal.takesNone, "このチームは、いま、メッセージを受け付けていません。"),
        ("only the owner of this team writes to its agents", .ownerOnly, "このチームのエージェントに書けるのは、既定の回答者だけです。"),
        ("no agent of this team takes messages at that target", .noAgent, "このエージェントは、いま、メッセージを受け付けていません。"),
        ("the team's runtime refused the message", .runtime(nil), "チームのランタイムが受け付けませんでした。"),
        ("the team's runtime refused the message: signature", .runtime(.signature), "チームのランタイムが受け付けませんでした（署名が合いません）。"),
        ("the team's runtime refused the message: custody", .custody, "この Mac の鍵は、このチームが受け付ける場所にありません。"),
        ("the team's node refused the message", .node, "チームのノードが受け付けませんでした。"),
        ("something the node never says", .node, "チームのノードが受け付けませんでした。"),
    ])
    func refusalSentences(said: String, kind: MessageRefusal, sentence: String) async throws {
        node.conversationAnswer = .success(refusedConversation(reason: said))
        let store = store(ownDevice: .mac)
        await store.refresh()
        let line = try #require(store.refusalLine(of: store.thread[0]))
        #expect(line.refusal == kind && line.sentence == sentence)
        #expect(store.stateLine(of: store.thread[0]) == nil)
        #expect(store.refusalLine(of: store.thread[1]) == nil && store.refusalLine(of: store.thread[2]) == nil)
        #expect(!line.sentence.contains(said) || said.isEmpty, "the node's own sentence is never drawn")
    }

    @Test("a refused message the node gave no word for is the team node's own")
    func refusedWithoutAWord() async throws {
        node.conversationAnswer = .success(refusedConversation(reason: nil))
        let store = store()
        await store.refresh()
        #expect(try #require(store.refusalLine(of: store.thread[0])).refusal == .node)
    }

    @Test("write again puts the words of a message the node refused or let expire in front of what has been written since, and keeps the message the node holds")
    func writeAgain() async throws {
        let store = store()
        await store.refresh()
        let refused = "00112233445566778899aabbccddeeff"
        let expired = "ffeeddccbbaa99887766554433221100"
        #expect(store.writeAgain(refused) && store.draft == "Who is on call?")
        store.draft = "next"
        #expect(store.writeAgain(expired) && store.draft == "Stop the release.\n\nnext")
        #expect(store.thread.count == 6 && store.refusalLine(of: store.thread[0]) != nil, "the message the node holds stays as the record")
        #expect(store.keptMessages.isEmpty, "nothing is kept to be sent")
    }

    @Test("write again waits while a message is being signed: the composer is the one that is signed, and words put in front of it would be sent with it")
    func writeAgainWaitsForSigning() async throws {
        let gate = GatedMessageSigner(inner: signer)
        let store = store(key: gate)
        await store.refresh()
        store.draft = "next"
        let sending = Task { await store.send() }
        await waitUntil { gate.arrived > 0 }
        #expect(store.isSigning && !store.writeAgain("00112233445566778899aabbccddeeff") && store.draft == "next")
        gate.release()
        await sending.value
        #expect(store.writeAgain("00112233445566778899aabbccddeeff") && store.draft == "Who is on call?", "and once it is kept the words come back")
    }

    @Test("write again does nothing for a message that is not refused or expired, for one that is not there, and while a message is being signed")
    func writeAgainRefuses() async throws {
        let store = store()
        await store.refresh()
        store.draft = "mine"
        #expect(!store.writeAgain("a0b1c2d3e4f5061728394a5b6c7d8e9f") && !store.writeAgain("0123456789abcdef0123456789abcdef") && !store.writeAgain("nothing"))
        #expect(!store.writeAgain("c-0002"), "a reply is not written again")
        #expect(store.draft == "mine")
    }

    @Test("a message the node refused for good comes back to the composer when it is discarded, in front of what has been written since")
    func discard() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes"))]
        let store = store()
        await store.refresh()
        store.draft = "first"
        await store.send()
        let pending = try #require(store.keptMessages.first)
        #expect(pending.isFinallyRefused && store.stateLine(of: ThreadEntry(content: .kept(pending))) == Ja.Talk.Kept.failed("only the owner writes"))
        var stopped = pending
        stopped.stopUnreachable()
        #expect(store.stateLine(of: ThreadEntry(content: .kept(stopped))) == Ja.Talk.Kept.unreachable, "a message the node never took in its hour says the node was not reached")
        #expect(ThreadEntry(content: .kept(pending)).hasProblem, "a message refused for good is a problem")
        store.draft = "second"
        #expect(store.discard(pending.id))
        #expect(store.draft == "first\n\nsecond" && store.keptMessages.isEmpty)
        store.draft = ""
        #expect(!store.discard(pending.id))
    }

    @Test("words that cannot be sent say so before anything is signed, and cannot be sent", arguments: [
        ("a\u{202E}b", MessageError.hiddenCharacter), (String(repeating: "a", count: 4001), MessageError.textTooLong),
    ])
    func refused(text: String, problem: MessageError) async {
        let store = store()
        await store.refresh()
        store.draft = text
        #expect(store.textProblem == problem && !store.canSend)
        await store.send()
        #expect(node.submitted.isEmpty && signer.reasons.isEmpty)
    }

    @Test("an empty or blank composer cannot send, and a conversation with no signer only reads")
    func cannotSend() async {
        let store = store()
        store.draft = " \n "
        #expect(!store.canSend && store.textProblem == nil)
        let reading = self.store(signed: false)
        reading.draft = "hello"
        #expect(!reading.canSend)
    }

    @Test("while a message waits for Face ID a second send does nothing: one prompt, one message")
    func oneSendAtATime() async {
        let gate = GatedMessageSigner(inner: signer)
        let store = store(key: gate)
        await store.refresh()
        store.draft = "hello"
        let first = Task { await store.send() }
        await waitUntil { gate.arrived > 0 }
        #expect(gate.arrived == 1 && store.isSigning && !store.canSend)
        let second = Task { await store.send() }
        for _ in 0..<100 { await Task.yield() }
        gate.release()
        await first.value
        await second.value
        #expect(gate.arrived == 1 && signer.reasons.count == 1)
        #expect(node.submitted.count == 1 && store.draft.isEmpty && !store.isSigning)
    }

    @Test("words put in the composer while Face ID is asked stay: only what was signed is cleared, and only when the composer still holds it")
    func wordsTypedWhileSigning() async {
        let gate = GatedMessageSigner(inner: signer)
        let store = store(key: gate)
        await store.refresh()
        store.draft = "hello"
        let sending = Task { await store.send() }
        await waitUntil { gate.arrived > 0 }
        store.draft = "hello, and another thing"
        gate.release()
        await sending.value
        #expect(node.submitted.map(\.message.text) == ["hello"], "what was signed is what was in the composer when it was asked")
        #expect(store.draft == "hello, and another thing", "the words put there meanwhile are not cleared with the ones signed")
    }

    @Test("a space or a line feed put in the composer while Face ID is asked is not words: the composer is cleared, so that a second press does not send the same message again")
    func blankSpaceTypedWhileSigning() async {
        for typed in ["hello ", " hello", "hello\n", "\n hello \t"] {
            let gate = GatedMessageSigner(inner: signer)
            let store = store(key: gate)
            await store.refresh()
            store.draft = "hello"
            let sending = Task { await store.send() }
            await waitUntil { gate.arrived > 0 }
            store.draft = typed
            gate.release()
            await sending.value
            #expect(store.draft.isEmpty, "\(typed.debugDescription) is only blank space around what was signed")
            #expect(!store.canSend, "nothing is left to send again")
        }
    }

    @Test("a kept message cannot be discarded while another is signed, and can be once it is kept")
    func discardWaitsForSigning() async throws {
        node.submitAnswers = [.failure(NodeError.http(status: 409, message: "only the owner writes"))]
        let first = store()
        await first.refresh()
        first.draft = "first"
        await first.send()
        let refused = try #require(first.keptMessages.first)
        #expect(refused.isFinallyRefused)
        // The same kept messages, and a key that waits for the owner's face.
        let gate = GatedMessageSigner(inner: signer)
        let store = store(key: gate, idSeed: 100)
        await store.refresh()
        store.draft = "next"
        let sending = Task { await store.send() }
        await waitUntil { gate.arrived > 0 }
        #expect(!store.discard(refused.id) && store.keptMessages.map(\.id) == [refused.id] && store.draft == "next", "nothing is let go of or put in front of the words that are signed")
        gate.release()
        await sending.value
        let discarded = store.discard(refused.id)
        #expect(discarded && store.draft == "first", Comment(rawValue: "once the message is kept, the discard works: \(discarded) draft=\(store.draft.debugDescription)"))
    }

    @Test("a message that could not be kept leaves the words in the composer and says why")
    func notKept() async {
        let store = store()
        await store.refresh()
        storage.failsToWrite = true
        store.draft = "hello"
        await store.send()
        #expect(store.draft == "hello" && store.sendFailure == Ja.Talk.Kept.notKept && node.submitted.isEmpty)
    }

    @Test("a draft changed only in how a character is composed is still saved: String == would take the two as one")
    func draftScalars() {
        let first = store()
        first.draft = "caf\u{E9}"
        first.draft = "cafe\u{301}"
        #expect(MessageBody.isIdentical(store().draft, "cafe\u{301}"))
    }

    @Test("what is written is kept for its conversation and not for another")
    func draftsPerConversation() {
        let first = store()
        first.draft = "for the lead"
        let again = store()
        #expect(again.draft == "for the lead")
        #expect(store(talkWith: "swe-1").draft.isEmpty)
    }
}
