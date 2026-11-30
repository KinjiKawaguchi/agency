@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// A recognizer that does what the test says: the permission, where each language is recognized, and the events it reports.
private final class FakeSpeech: SpeechInput, @unchecked Sendable {
    private let lock = NSLock()
    private var answer: SpeechPermission
    private var places: [SpeechLanguage: SpeechAvailability]
    private var continuation: AsyncStream<SpeechEvent>.Continuation?
    private var _asked = 0
    private var _listens: [(language: SpeechLanguage, mayUseServers: Bool)] = []
    private var _stops = 0

    init(permission: SpeechPermission = .granted, places: [SpeechLanguage: SpeechAvailability] = [.japanese: .onDevice, .english: .onDevice]) {
        answer = permission
        self.places = places
    }

    var asked: Int { lock.withLock { _asked } }
    var listens: [(language: SpeechLanguage, mayUseServers: Bool)] { lock.withLock { _listens } }
    var stops: Int { lock.withLock { _stops } }
    func set(permission: SpeechPermission) { lock.withLock { answer = permission } }

    func permission() async -> SpeechPermission { lock.withLock { _asked += 1; return answer } }
    func availability(of language: SpeechLanguage) -> SpeechAvailability { lock.withLock { places[language] ?? .unavailable(.languageNotSupported) } }

    func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        lock.withLock { _listens.append((language, mayUseServers)); self.continuation = continuation }
        return stream
    }

    func stop() { lock.withLock { _stops += 1 } }

    /// What the recognizer reports.
    func emit(_ event: SpeechEvent) { _ = lock.withLock { continuation }?.yield(event) }
    /// The recognizer is over, as it is after a stop.
    func finish() {
        emit(.ended)
        lock.withLock { continuation }?.finish()
    }
}

@MainActor
@Suite("VoiceInputStore")
struct VoiceInputStoreTests {
    /// What voice wrote, in order, and whether it may listen now.
    private final class Page {
        var written: [(words: String, separator: String)] = []
        var isBusy = false
    }

    private func make(_ speech: FakeSpeech, preferences: MemorySpeechPreferences = MemorySpeechPreferences(), page: Page = Page()) -> (VoiceInputStore, Page) {
        let store = VoiceInputStore(input: speech, preferences: preferences, canListen: { !page.isBusy }, write: { page.written.append(($0, $1)) })
        return (store, page)
    }

    /// Lets the task that reads the recognizer's events run.
    private func settle() async { for _ in 0..<50 { await Task.yield() } }

    @Test("a refused permission is said, nothing listens, and a press asks again, so that a changed setting is used")
    func denied() async {
        let speech = FakeSpeech(permission: .denied)
        let (voice, _) = make(speech)
        await voice.press()
        #expect(voice.state == .denied && speech.listens.isEmpty && speech.asked == 1)
        speech.set(permission: .granted)
        await voice.press()
        #expect(voice.state == .listening && speech.asked == 2)
    }

    @Test("a press listens on the device, in the language chosen, and a second press stops it, finishing what was heard")
    func listensAndStops() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        #expect(voice.state == .listening && voice.isListening)
        #expect(speech.listens.count == 1 && speech.listens[0].language == .japanese && !speech.listens[0].mayUseServers)
        speech.emit(.words("明日の会議", isFinal: false))
        await settle()
        #expect(voice.interim == "明日の会議" && page.written.isEmpty, "what is being said is shown apart, and is not the draft")
        await voice.press()
        #expect(voice.state == .stopping && speech.stops == 1)
        speech.emit(.words("明日の会議について", isFinal: true))
        speech.finish()
        await settle()
        #expect(page.written.map(\.words) == ["明日の会議について"] && voice.interim.isEmpty && voice.state == .idle)
    }

    @Test("words that were heard and not finished when recognition ends are written, not lost")
    func unfinishedWordsAreKept() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        speech.emit(.words("hello", isFinal: false))
        speech.finish()
        await settle()
        #expect(page.written.map(\.words) == ["hello"] && voice.state == .idle)
    }

    @Test("phrases are joined as the language is written: Japanese with no space, English with one")
    func separators() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        speech.emit(.words("こんにちは", isFinal: true))
        await settle()
        #expect(page.written.last?.separator == "")
        speech.finish()
        await settle()
        voice.choose(.english)
        await voice.press()
        speech.emit(.words("hello", isFinal: true))
        await settle()
        #expect(page.written.last?.separator == " ")
    }

    @Test("a language recognized by the maker's servers is asked about first; yes is remembered for that language, no listens to nothing")
    func servers() async {
        let speech = FakeSpeech(places: [.japanese: .viaServers, .english: .viaServers])
        let preferences = MemorySpeechPreferences()
        let (voice, _) = make(speech, preferences: preferences)
        await voice.press()
        #expect(voice.state == .askingToUseServers(.japanese) && speech.listens.isEmpty, "the audio is not heard before the owner says yes")
        voice.answerServers(accepting: false)
        #expect(voice.state == .idle && speech.listens.isEmpty && !preferences.acceptsServers(for: .japanese))
        await voice.press()
        voice.answerServers(accepting: true)
        #expect(voice.state == .listening && speech.listens.map(\.mayUseServers) == [true] && preferences.acceptsServers(for: .japanese))
        speech.finish()
        await settle()
        await voice.press()
        #expect(voice.state == .listening && speech.listens.count == 2, "it is not asked again for the language it was accepted for")
        speech.finish()
        await settle()
        voice.choose(.english)
        await voice.press()
        #expect(voice.state == .askingToUseServers(.english), "another language is asked about by itself")
    }

    @Test("a language the platform cannot recognize, or not now, is said, and typing goes on")
    func unavailable() async {
        let speech = FakeSpeech(places: [.japanese: .unavailable(.notAvailableNow)])
        let (voice, _) = make(speech)
        await voice.press()
        #expect(voice.state == .unavailable(Ja.Talk.Voice.notAvailableNow) && speech.listens.isEmpty)
        voice.choose(.english)
        await voice.press()
        #expect(voice.state == .unavailable(Ja.Talk.Voice.languageNotSupported))
    }

    @Test("recognition that ends by itself says why, and writes what it had heard")
    func failures() async {
        for (failure, words) in [(SpeechFailure.noSpeech, Ja.Talk.Voice.noSpeech), (.interrupted, Ja.Talk.Voice.interrupted), (.other, Ja.Talk.Voice.failed)] {
            let speech = FakeSpeech()
            let (voice, page) = make(speech)
            await voice.press()
            speech.emit(.words("half", isFinal: false))
            speech.emit(.failed(failure))
            await settle()
            #expect(voice.state == .failed(words) && page.written.map(\.words) == ["half"], "\(failure)")
        }
    }

    @Test("it does not start while the page is busy (a message is being signed), and asks for nothing")
    func busy() async {
        let speech = FakeSpeech()
        let page = Page()
        page.isBusy = true
        let (voice, _) = make(speech, page: page)
        await voice.press()
        #expect(voice.state == .idle && speech.asked == 0 && speech.listens.isEmpty)
    }

    @Test("leaving the screen stops at once, writes what was heard, lets the audio go, and drops what comes after")
    func leaving() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        speech.emit(.words("one", isFinal: true))
        speech.emit(.words("two", isFinal: false))
        await settle()
        voice.leave()
        #expect(voice.state == .idle && speech.stops == 1 && voice.interim.isEmpty)
        speech.emit(.words("three", isFinal: true))
        await settle()
        #expect(page.written.map(\.words) == ["one", "two"], "what was on the screen is kept, and what came after is not")
        voice.leave()
        #expect(speech.stops == 1, "it does nothing when nothing listens")
    }

    @Test("sending stops at once and lets go of what is not written: not the interim words, and not a final that comes late")
    func sending() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        speech.emit(.words("written", isFinal: true))
        speech.emit(.words("not yet", isFinal: false))
        await settle()
        voice.stopForSending()
        #expect(voice.state == .idle && speech.stops == 1 && voice.interim.isEmpty)
        speech.emit(.words("not yet, and late", isFinal: true))
        speech.finish()
        await settle()
        #expect(page.written.map(\.words) == ["written"])
    }

    @Test("the language is chosen, kept on the device and read back, and not changed while listening")
    func language() async {
        let preferences = MemorySpeechPreferences()
        let speech = FakeSpeech()
        let (voice, _) = make(speech, preferences: preferences)
        #expect(voice.language == .japanese)
        voice.choose(.english)
        #expect(voice.language == .english && preferences.language() == .english)
        await voice.press()
        voice.choose(.japanese)
        #expect(voice.language == .english, "not under the words being heard")
        let again = VoiceInputStore(input: speech, preferences: preferences, canListen: { true }, write: { _, _ in })
        #expect(again.language == .english)
    }

    @Test("presses while it is asking or stopping do nothing")
    func pressesInBetween() async {
        let speech = FakeSpeech(places: [.japanese: .viaServers])
        let (voice, _) = make(speech)
        await voice.press()
        #expect(voice.state == .askingToUseServers(.japanese))
        await voice.press()
        #expect(voice.state == .askingToUseServers(.japanese) && speech.asked == 1)
    }
}
