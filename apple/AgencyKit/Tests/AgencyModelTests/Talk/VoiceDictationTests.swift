@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Voice and the composer together: what is heard goes into the draft for the owner to read, and sending is the composer's, as for typed words.
@MainActor
@Suite("Voice input into the composer")
struct VoiceDictationTests {
    /// A recognizer driven by the test.
    private final class Speech: SpeechInput, @unchecked Sendable {
        private let lock = NSLock()
        private var continuation: AsyncStream<SpeechEvent>.Continuation?
        func permission() async -> SpeechPermission { .granted }
        func availability(of language: SpeechLanguage) -> SpeechAvailability { .onDevice }
        func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
            let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
            lock.withLock { self.continuation = continuation }
            return stream
        }
        func stop() {}
        func leave() {}
        func emit(_ event: SpeechEvent) { _ = lock.withLock { continuation }?.yield(event) }
    }

    /// Every text the draft was kept as.
    private final class RecordingDrafts: TalkDraftStorage, @unchecked Sendable {
        private let lock = NSLock()
        private var _saved: [String] = []
        var saved: [String] { lock.withLock { _saved } }
        func load(_ key: String) -> String { "" }
        func save(_ text: String, for key: String) { lock.withLock { _saved.append(text) } }
    }

    private let signer: CountingMessageSigner
    private let node: FakeTalkNode
    private let clock = TalkClock()
    private let storage = MemoryMessageStorage()
    private let drafts = RecordingDrafts()
    private let speech = Speech()

    init() throws {
        signer = try CountingMessageSigner()
        node = FakeTalkNode(devices: try deviceList(key: signer.publicKey.string))
        node.now = clock.now
        node.conversationAnswer = .success(conversationAnswer(String(decoding: talkSample("conversation.client"), as: UTF8.self)))
    }

    /// The conversation and the voice, joined as the app joins them.
    private func make(key: (any DeviceSigner)? = nil) -> (ConversationStore, VoiceInputStore) {
        let outbox = MessageOutbox(storage: storage, submitter: node, now: { [clock] in clock.now })
        let conversation = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: node, outbox: outbox,
            signer: DeviceMessageSigner(poster: node, signer: key ?? signer, randomBytes: { (0..<16).map(UInt8.init) }, clock: { [clock] in clock.now }),
            drafts: drafts, retry: .never, now: { [clock] in clock.now }
        )
        let voice = VoiceInputStore(
            input: speech, settings: VoiceSettingsStore(input: speech, preferences: MemorySpeechPreferences(language: .english)), canListen: { [weak conversation] in conversation?.isSigning == false },
            write: { [weak conversation] words, separator in conversation?.appendDictated(words, separator: separator) }
        )
        conversation.willSign = { voice.stopForSending() }
        return (conversation, voice)
    }

    /// Turns for an event that must not land (one that comes after listening stopped), to give it its chance. A change the test waits for is waited on with `waitUntil`, never with this.
    private func letALateEventTry() async { for _ in 0..<50 { await Task.yield() } }

    @Test("what is heard goes into the draft, after what is typed, and nothing is signed, kept or sent by it")
    func writesTheDraftOnly() async {
        let (conversation, voice) = make()
        conversation.draft = "Please look at"
        await voice.press()
        speech.emit(.words("the failing build", isFinal: false))
        await waitUntil { voice.interim == "the failing build" }
        #expect(conversation.draft == "Please look at", "the words still being said are not the draft")
        speech.emit(.words("the failing build", isFinal: true))
        speech.emit(.ended)
        await waitUntil { conversation.draft != "Please look at" && voice.state == .idle }
        #expect(conversation.draft == "Please look at the failing build")
        #expect(signer.reasons.isEmpty, "nothing was signed")
        #expect(node.submitted.isEmpty && conversation.keptMessages.isEmpty, "nothing was kept or sent")
        #expect(drafts.saved.last == "Please look at the failing build", "the draft is kept as typed words are")
    }

    @Test("what is being said is never kept as a draft")
    func interimIsNotKept() async {
        let (conversation, voice) = make()
        await voice.press()
        speech.emit(.words("not yet final", isFinal: false))
        await waitUntil { !voice.interim.isEmpty }
        #expect(voice.interim == "not yet final" && conversation.draft.isEmpty)
        #expect(!drafts.saved.contains { $0.contains("not yet final") }, "no draft was kept with the words still being said")
    }

    @Test("Japanese is joined to what is written with no space, and English with one")
    func joins() async {
        let (conversation, voice) = make()
        conversation.draft = "お願いします"
        conversation.appendDictated("今日中に", separator: "")
        #expect(conversation.draft == "お願いします今日中に")
        conversation.appendDictated("tomorrow", separator: " ")
        #expect(conversation.draft == "お願いします今日中に tomorrow")
        conversation.draft = "Please look at it "
        conversation.appendDictated("tomorrow", separator: " ")
        #expect(conversation.draft == "Please look at it tomorrow", "no second space after a space")
        conversation.draft = "Please look at it\n"
        conversation.appendDictated("tomorrow", separator: " ")
        #expect(conversation.draft == "Please look at it\ntomorrow", "and none after a line feed")
        conversation.draft = "お願いします今日中に tomorrow"
        conversation.appendDictated("  \n ", separator: " ")
        #expect(conversation.draft == "お願いします今日中に tomorrow", "blank words are nothing")
        _ = voice
    }

    @Test("recognized words are checked as typed ones are: a hidden character is refused before anything is signed")
    func checkedAsTyped() async {
        let (conversation, voice) = make()
        await voice.press()
        speech.emit(.words("hello\u{202E}world", isFinal: true))
        speech.emit(.ended)
        await waitUntil { !conversation.draft.isEmpty && voice.state == .idle }
        #expect(conversation.draft == "hello\u{202E}world")
        #expect(conversation.textProblem != nil && !conversation.canSend, "the words are refused, and there is nothing to send")
        #expect(signer.reasons.isEmpty)
    }

    @Test("pressing send while listening stops listening first: what is signed is the draft, not the words still being said, and a final that comes late is not in the next message")
    func sendingStopsListening() async {
        let gate = GatedMessageSigner(inner: signer)
        let (conversation, voice) = make(key: gate)
        await conversation.refresh()
        conversation.draft = "first words"
        await voice.press()
        speech.emit(.words("and these are still being said", isFinal: false))
        await waitUntil { !voice.interim.isEmpty }
        let sending = Task { await conversation.send() }
        await waitUntil { gate.arrived > 0 }
        #expect(voice.state == .idle && voice.interim.isEmpty, "listening stopped when the words were read to be signed")
        speech.emit(.words("and these are still being said, and more", isFinal: true))
        speech.emit(.ended)
        await letALateEventTry()
        gate.release()
        await sending.value
        #expect(node.submitted.map(\.message.text) == ["first words"], "what was signed is what was in the composer")
        #expect(conversation.draft.isEmpty, "and what came late did not land in the next message")
    }

    @Test("it does not start listening while a message is being signed")
    func notWhileSigning() async {
        let gate = GatedMessageSigner(inner: signer)
        let (conversation, voice) = make(key: gate)
        await conversation.refresh()
        conversation.draft = "hello"
        let sending = Task { await conversation.send() }
        await waitUntil { gate.arrived > 0 }
        await voice.press()
        #expect(voice.state == .idle)
        gate.release()
        await sending.value
    }

    @Test("words that come into the draft from voice while it is being signed are let go, whatever asks")
    func notIntoTheSignedDraft() async {
        let gate = GatedMessageSigner(inner: signer)
        let (conversation, _) = make(key: gate)
        await conversation.refresh()
        conversation.draft = "signed words"
        let sending = Task { await conversation.send() }
        await waitUntil { gate.arrived > 0 }
        conversation.appendDictated("late words", separator: " ")
        #expect(conversation.draft == "signed words", "nothing is added to the draft that is being signed")
        gate.release()
        await sending.value
        #expect(conversation.draft.isEmpty && node.submitted.map(\.message.text) == ["signed words"])
    }

    @Test("a refused permission leaves typing and sending as they were")
    func deniedLeavesTyping() async {
        final class Denied: SpeechInput, @unchecked Sendable {
            func permission() async -> SpeechPermission { .denied }
            func availability(of language: SpeechLanguage) -> SpeechAvailability { .onDevice }
            func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> { AsyncStream { $0.finish() } }
            func stop() {}
            func leave() {}
        }
        let outbox = MessageOutbox(storage: storage, submitter: node, now: { [clock] in clock.now })
        let conversation = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: node, outbox: outbox,
            signer: DeviceMessageSigner(poster: node, signer: signer, randomBytes: { (0..<16).map(UInt8.init) }, clock: { [clock] in clock.now }),
            drafts: drafts, retry: .never, now: { [clock] in clock.now }
        )
        let voice = VoiceInputStore(input: Denied(), settings: VoiceSettingsStore(input: Denied(), preferences: MemorySpeechPreferences()), canListen: { true }, write: { conversation.appendDictated($0, separator: $1) })
        await voice.press()
        #expect(voice.state == .denied)
        conversation.draft = "typed instead"
        #expect(conversation.canSend)
        await conversation.refresh()
        await conversation.send()
        #expect(node.submitted.map(\.message.text) == ["typed instead"])
    }
}
