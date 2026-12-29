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
    private var _leaves = 0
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
    func set(places next: [SpeechLanguage: SpeechAvailability]) { lock.withLock { places = next } }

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

    /// The app is not the one in use, or the owner took the agreement back: the run ends at once, as the real one does.
    func leave() {
        lock.withLock { _leaves += 1 }
        finish()
    }
    var leaves: Int { lock.withLock { _leaves } }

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
    func leave() {}
    func emit(_ event: SpeechEvent, run: Int) { _ = lock.withLock { continuations[run] }.yield(event) }
}

@MainActor
@Suite("VoiceInputStore")
struct VoiceInputStoreTests {
    /// What voice wrote, in order, and whether it may listen now.
    private final class Page {
        var written: [(words: String, separator: String)] = []
        var isBusy = false
        /// How many times the voice row of the settings was asked for.
        var opened = 0
    }

    private func make(_ speech: any SpeechInput, preferences: MemorySpeechPreferences = MemorySpeechPreferences(), page: Page = Page()) -> (VoiceInputStore, Page) {
        let settings = VoiceSettingsStore(input: speech, preferences: preferences)
        let store = VoiceInputStore(input: speech, settings: settings, canListen: { !page.isBusy }, write: { page.written.append(($0, $1)) }, openSettings: { page.opened += 1 })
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
        voice.settings.choose(.english)
        await voice.press()
        speech.emit(.words("hello", isFinal: true))
        await settle()
        #expect(page.written.last?.separator == " ")
    }

    private static let away: [SpeechLanguage: SpeechAvailability] = [.japanese: .viaServers, .english: .viaServers]

    @Test("a language recognized by the maker's servers is not heard before the owner agrees: the press asks where it is, and agreeing listens")
    func servers() async {
        let speech = FakeSpeech(places: Self.away)
        let preferences = MemorySpeechPreferences()
        let (voice, page) = make(speech, preferences: preferences)
        await voice.press()
        #expect(voice.isAsking && voice.state == .idle && speech.listens.isEmpty && speech.asked == 0 && page.opened == 0, "the audio is not heard, and the microphone is not asked for, before the owner says yes")
        await voice.agree()
        #expect(!voice.isAsking && preferences.acceptsServers() && voice.state == .listening && speech.listens.map(\.mayUseServers) == [true])
        speech.finish()
        await settle()
        voice.settings.choose(.english)
        await voice.press()
        #expect(!voice.isAsking && voice.state == .listening && speech.listens.count == 2 && page.opened == 0, "one agreement is for every language")
    }

    @Test("cancelling the microphone's question keeps nothing and listens to nothing, and the next press asks again")
    func cancelled() async {
        let speech = FakeSpeech(places: Self.away)
        let preferences = MemorySpeechPreferences()
        let (voice, _) = make(speech, preferences: preferences)
        await voice.press()
        voice.cancel()
        await voice.agree()
        #expect(!voice.isAsking && !preferences.acceptsServers() && speech.listens.isEmpty && speech.asked == 0)
        await voice.press()
        #expect(voice.isAsking)
    }

    @Test("switched off while the microphone's question stands, agreeing keeps no agreement")
    func offWhileTheQuestionStands() async {
        let speech = FakeSpeech(places: Self.away)
        let preferences = MemorySpeechPreferences()
        let (voice, page) = make(speech, preferences: preferences)
        await voice.press()
        voice.settings.turn(false)
        await voice.agree()
        #expect(!voice.isAsking && !preferences.acceptsServers() && speech.listens.isEmpty && speech.asked == 0 && page.opened == 0)
    }

    @Test("a message that began to be signed while the question stood starts nothing after the agreement")
    func busyAfterTheQuestion() async {
        let speech = FakeSpeech(places: Self.away)
        let (voice, page) = make(speech)
        await voice.press()
        page.isBusy = true
        await voice.agree()
        #expect(voice.state == .idle && speech.listens.isEmpty && speech.asked == 0)
    }

    @Test("a screen that was left closes its question: agreeing afterwards keeps nothing and starts nothing")
    func leftWithTheQuestion() async {
        let speech = FakeSpeech(places: Self.away)
        let preferences = MemorySpeechPreferences()
        let (voice, _) = make(speech, preferences: preferences)
        await voice.press()
        voice.leave()
        #expect(!voice.isAsking)
        await voice.agree()
        #expect(!preferences.acceptsServers() && speech.listens.isEmpty && speech.asked == 0)
    }

    @Test("a language that cannot be recognized by the time of the agreement is said, and nothing listens")
    func goneAfterTheQuestion() async {
        let speech = FakeSpeech(places: Self.away)
        let (voice, _) = make(speech)
        await voice.press()
        speech.set(places: [.japanese: .unavailable(.notAvailableNow)])
        await voice.agree()
        #expect(voice.state == .unavailable(Ja.Talk.Voice.notAvailableNow) && speech.listens.isEmpty && speech.asked == 0)
    }

    @Test("switching voice off while the microphone listens ends the run at once, and takes the agreement back")
    func offEndsTheRun() async {
        let speech = FakeSpeech(places: Self.away)
        let preferences = MemorySpeechPreferences(acceptsServers: true)
        let (voice, _) = make(speech, preferences: preferences)
        await voice.press()
        #expect(voice.state == .listening)
        voice.settings.turn(false)
        await settle()
        #expect(speech.leaves == 1 && voice.state == .idle && !preferences.acceptsServers(), "the audio does not go on to the servers after the owner said no")
    }

    @Test("switched off while the owner is asked for the microphone, nothing listens when the answer comes, though voice was turned on again")
    func offAndOnDuringThePermission() async {
        let speech = FakeSpeech(places: Self.away)
        speech.holdPermission()
        let preferences = MemorySpeechPreferences(acceptsServers: true)
        let (voice, page) = make(speech, preferences: preferences)
        let press = Task { await voice.press() }
        await waitUntil { speech.isAsking }
        voice.settings.turn(false)
        voice.settings.turn(true)
        speech.answerPermission()
        await press.value
        #expect(voice.state == .idle && speech.listens.isEmpty && page.opened == 0 && !preferences.acceptsServers(), "the agreement was taken back: it is not the one the press read")
    }

    @Test("with voice switched off a press opens the settings and asks for nothing, and switching it on again listens")
    func off() async {
        let speech = FakeSpeech()
        let (voice, page) = make(speech)
        voice.settings.turn(false)
        await voice.press()
        #expect(voice.state == .idle && !voice.isAsking && speech.listens.isEmpty && speech.asked == 0 && page.opened == 1)
        voice.settings.turn(true)
        await voice.press()
        #expect(voice.state == .listening && page.opened == 1)
    }

    @Test("the microphone is named by what a press does: start, stop, or (only with voice switched off) the settings; a language waiting for the agreement keeps the start name")
    func micWord() async {
        let speech = FakeSpeech(places: [.japanese: .viaServers, .english: .onDevice])
        let (voice, _) = make(speech, preferences: MemorySpeechPreferences(language: .english))
        voice.settings.choose(.japanese)
        voice.settings.cancel()
        let waiting = make(speech).0
        #expect(waiting.micWord == Ja.Talk.Voice.start && waiting.settings.place == .viaServers(isAgreed: false), "waiting for the agreement is not named")
        voice.settings.turn(false)
        #expect(voice.micWord == Ja.Talk.Voice.off)
        voice.settings.turn(true)
        await voice.press()
        #expect(voice.isListening && voice.micWord == Ja.Talk.Voice.stop)
        voice.settings.turn(false)
        #expect(voice.micWord == Ja.Talk.Voice.stop, "it is still stopped by the press while it listens")
    }

    @Test("turning voice off while the owner is asked for the microphone starts nothing when the answer comes")
    func offWhileAsking() async {
        let speech = FakeSpeech()
        speech.holdPermission()
        let (voice, _) = make(speech)
        let pressing = Task { await voice.press() }
        await waitUntil { speech.isAsking }
        voice.settings.turn(false)
        speech.answerPermission()
        await pressing.value
        #expect(voice.state == .idle && speech.listens.isEmpty)
    }

    @Test("a language the platform cannot recognize, or not now, is said, and typing goes on")
    func unavailable() async {
        let speech = FakeSpeech(places: [.japanese: .unavailable(.notAvailableNow)])
        let (voice, _) = make(speech)
        await voice.press()
        #expect(voice.state == .unavailable(Ja.Talk.Voice.notAvailableNow) && speech.listens.isEmpty)
        voice.settings.choose(.english)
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

    @Test("the language is chosen in the settings, kept on the device, and read by the next press and by a store made later; a run keeps the language it began in")
    func language() async {
        let preferences = MemorySpeechPreferences()
        let speech = FakeSpeech()
        let (voice, page) = make(speech, preferences: preferences)
        #expect(voice.settings.language == .japanese)
        voice.settings.choose(.english)
        #expect(voice.settings.language == .english && preferences.language() == .english)
        await voice.press()
        voice.settings.choose(.japanese)
        speech.emit(.words("hello", isFinal: true))
        await settle()
        #expect(page.written.last?.separator == " ", "the words of the run are joined as the language it began in is written")
        let again = VoiceSettingsStore(input: speech, preferences: preferences)
        #expect(again.language == .japanese)
    }

    @Test("leaving while the owner is being asked starts nothing when the answer comes back, even if it is yes")
    func leavingWhileAsking() async {
        let speech = FakeSpeech()
        speech.holdPermission()
        let (voice, _) = make(speech)
        let pressing = Task { await voice.press() }
        await waitUntil { speech.isAsking }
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
        await waitUntil { speech.questionsWaiting >= 1 }
        voice.leave()
        let second = Task { await voice.press() }
        await waitUntil { speech.questionsWaiting >= 2 }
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
        await waitUntil { speech.isAsking }
        page.isBusy = true
        speech.answerPermission()
        await pressing.value
        #expect(voice.state == .idle && speech.listens.isEmpty, "signing began while the owner was asked")

        let servers = FakeSpeech(places: [.japanese: .viaServers])
        let busyPage = Page()
        busyPage.isBusy = true
        let (second, _) = make(servers, preferences: MemorySpeechPreferences(acceptsServers: true), page: busyPage)
        await second.press()
        #expect(second.state == .idle && servers.listens.isEmpty && servers.asked == 0, "not while a message is being signed")
        busyPage.isBusy = false
        await second.press()
        #expect(second.state == .listening && servers.listens.map(\.mayUseServers) == [true])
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
        let speech = FakeSpeech()
        speech.holdPermission()
        let (voice, _) = make(speech)
        let pressing = Task { await voice.press() }
        await waitUntil { speech.isAsking }
        #expect(voice.state == .asking)
        await voice.press()
        #expect(voice.state == .asking && speech.asked == 1)
        speech.answerPermission()
        await pressing.value
        #expect(voice.state == .listening)
    }
}
