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
    private var permissionGates: [CheckedContinuation<Void, Never>] = []
    private var heldQuestions = 0

    init(permission: SpeechPermission = .granted, places: [SpeechLanguage: SpeechAvailability] = [.japanese: .onDevice, .english: .onDevice]) {
        answer = permission
        self.places = places
    }

    var asked: Int { lock.withLock { _asked } }
    var listens: [(language: SpeechLanguage, mayUseServers: Bool)] { lock.withLock { _listens } }
    var stops: Int { lock.withLock { _stops } }
    func set(permission: SpeechPermission) { lock.withLock { answer = permission } }

    /// The next `count` permission questions wait for the owner, each until `answerPermission()` (the oldest first).
    func holdPermission(_ count: Int = 1) { lock.withLock { heldQuestions = count } }
    func answerPermission() { lock.withLock { permissionGates.isEmpty ? nil : permissionGates.removeFirst() }?.resume() }
    /// How many questions are waiting for the owner.
    var questionsWaiting: Int { lock.withLock { permissionGates.count } }
    var isAsking: Bool { questionsWaiting > 0 }

    func permission() async -> SpeechPermission {
        lock.withLock { _asked += 1 }
        if lock.withLock({ let held = heldQuestions > 0; if held { heldQuestions -= 1 }; return held }) {
            await withCheckedContinuation { continuation in lock.withLock { permissionGates.append(continuation) } }
        }
        return lock.withLock { answer }
    }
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

/// A recognizer whose every run is a stream of its own, so that the events of an earlier run can be sent after a later one began.
private final class SequencedSpeech: SpeechInput, @unchecked Sendable {
    private let lock = NSLock()
    private var continuations: [AsyncStream<SpeechEvent>.Continuation] = []
    var streams: Int { lock.withLock { continuations.count } }
    func permission() async -> SpeechPermission { .granted }
    func availability(of language: SpeechLanguage) -> SpeechAvailability { .onDevice }
    func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        lock.withLock { continuations.append(continuation) }
        return stream
    }
    func stop() {}
    func emit(_ event: SpeechEvent, run: Int) { _ = lock.withLock { continuations[run] }.yield(event) }
}

@MainActor
@Suite("VoiceInputStore")
struct VoiceInputStoreTests {
    /// What voice wrote, in order, and whether it may listen now.
    private final class Page {
        var written: [(words: String, separator: String)] = []
        var isBusy = false
    }

    private func make(_ speech: any SpeechInput, preferences: MemorySpeechPreferences = MemorySpeechPreferences(), page: Page = Page()) -> (VoiceInputStore, Page) {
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

    @Test("words that were heard and not finished when recognition ends are let go: the draft holds only what the recognizer said was final")
    func unfinishedWordsAreLetGo() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        speech.emit(.words("hello", isFinal: false))
        await settle()
        #expect(voice.interim == "hello")
        speech.finish()
        await settle()
        #expect(page.written.isEmpty && voice.state == .idle && voice.interim.isEmpty)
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

    @Test("recognition that ends by itself says why, and writes nothing of what was not finished")
    func failures() async {
        for (failure, words) in [(SpeechFailure.noSpeech, Ja.Talk.Voice.noSpeech), (.interrupted, Ja.Talk.Voice.interrupted), (.other, Ja.Talk.Voice.failed)] {
            let speech = FakeSpeech()
            let (voice, page) = make(speech)
            await voice.press()
            speech.emit(.words("half", isFinal: false))
            speech.emit(.failed(failure))
            await settle()
            #expect(voice.state == .failed(words) && page.written.isEmpty && voice.interim.isEmpty, "\(failure)")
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

    @Test("leaving the screen stops at once, lets the audio go, keeps what was finished and lets go of what was not, and drops what comes after")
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
        #expect(page.written.map(\.words) == ["one"], "the finished phrase is kept; the one still being said, and what came after, are not")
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

    @Test("leaving while the owner is being asked starts nothing when the answer comes back, even if it is yes")
    func leavingWhileAsking() async {
        let speech = FakeSpeech()
        speech.holdPermission()
        let (voice, _) = make(speech)
        let pressing = Task { await voice.press() }
        for _ in 0..<1000 where !speech.isAsking { await Task.yield() }
        #expect(voice.state == .asking)
        voice.leave()
        #expect(voice.state == .idle)
        speech.answerPermission()
        await pressing.value
        #expect(voice.state == .idle && speech.listens.isEmpty && speech.stops == 0, "the microphone was not turned on for a page that is gone")
        await voice.press()
        #expect(voice.state == .listening && speech.listens.count == 1, "a later press works")
    }

    @Test("a press that was waiting when the page was left does not start when its answer comes, even though a later press is asking by then: only the later one starts")
    func oldPressDoesNotStart() async {
        let speech = FakeSpeech()
        speech.holdPermission(2)
        let (voice, _) = make(speech)
        let first = Task { await voice.press() }
        for _ in 0..<1000 where speech.questionsWaiting < 1 { await Task.yield() }
        voice.leave()
        let second = Task { await voice.press() }
        for _ in 0..<1000 where speech.questionsWaiting < 2 { await Task.yield() }
        #expect(voice.state == .asking)
        speech.answerPermission()
        await first.value
        #expect(voice.state == .asking && speech.listens.isEmpty, "the answer of the press that was left does not start the microphone")
        speech.answerPermission()
        await second.value
        #expect(voice.state == .listening && speech.listens.count == 1, "the later press starts it, once")
    }

    @Test("a message that began to be signed while the permission was asked, or while the question about the servers was on screen, is not met by the microphone")
    func notWhileBusy() async {
        let speech = FakeSpeech()
        speech.holdPermission()
        let (voice, page) = make(speech)
        let pressing = Task { await voice.press() }
        for _ in 0..<1000 where !speech.isAsking { await Task.yield() }
        page.isBusy = true
        speech.answerPermission()
        await pressing.value
        #expect(voice.state == .idle && speech.listens.isEmpty, "signing began while the owner was asked")

        let servers = FakeSpeech(places: [.japanese: .viaServers])
        let preferences = MemorySpeechPreferences()
        let busyPage = Page()
        let (second, _) = make(servers, preferences: preferences, page: busyPage)
        await second.press()
        #expect(second.state == .askingToUseServers(.japanese))
        busyPage.isBusy = true
        second.answerServers(accepting: true)
        #expect(second.state == .idle && servers.listens.isEmpty, "signing began while the question was on screen")
        #expect(preferences.acceptsServers(for: .japanese), "the answer is still the owner's, and is kept")
        busyPage.isBusy = false
        await second.press()
        #expect(second.state == .listening && servers.listens.map(\.mayUseServers) == [true])
    }

    @Test("leaving while the question about the servers is on screen closes it, and an answer after that starts nothing")
    func leavingWhileQuestionIsOn() async {
        let speech = FakeSpeech(places: [.japanese: .viaServers])
        let (voice, _) = make(speech)
        await voice.press()
        voice.leave()
        #expect(voice.state == .idle)
        voice.answerServers(accepting: true)
        #expect(voice.state == .idle && speech.listens.isEmpty)
    }

    @Test("events that come after the run is over are not read: a failure after a send does not say a thing")
    func lateEvents() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        voice.stopForSending()
        speech.emit(.failed(.other))
        speech.emit(.words("late", isFinal: true))
        await settle()
        #expect(voice.state == .idle && voice.interim.isEmpty && page.written.isEmpty)
    }

    @Test("the events of an earlier run are not the later one's: an old `ended` does not stop the new run, and an old failure says nothing")
    func eventsOfAnEarlierRun() async {
        let speech = SequencedSpeech()
        let (voice, page) = make(speech)
        await voice.press()
        voice.leave()
        await voice.press()
        #expect(voice.state == .listening && speech.streams == 2)
        speech.emit(.ended, run: 0)
        speech.emit(.failed(.other), run: 0)
        speech.emit(.words("old", isFinal: true), run: 0)
        await settle()
        #expect(voice.state == .listening && page.written.isEmpty, "nothing of the old run is read")
        speech.emit(.words("new", isFinal: true), run: 1)
        await settle()
        #expect(page.written.map(\.words) == ["new"])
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
