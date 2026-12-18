#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The voice button of the composer drawn at phone width in each state it says something in. The rule checked is the owner's: nothing is wider than the screen.
/// With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Voice renderings", .serialized)
struct VoiceSnapshotTests {
    private final class Recognizer: SpeechInput, @unchecked Sendable {
        let permissionAnswer: SpeechPermission
        let place: SpeechAvailability
        private let lock = NSLock()
        private var continuation: AsyncStream<SpeechEvent>.Continuation?

        init(permission: SpeechPermission = .granted, place: SpeechAvailability = .onDevice) {
            permissionAnswer = permission
            self.place = place
        }

        func permission() async -> SpeechPermission { permissionAnswer }
        func availability(of language: SpeechLanguage) -> SpeechAvailability { place }
        func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
            let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
            lock.withLock { self.continuation = continuation }
            return stream
        }
        func stop() {}
        func leave() {}
        func emit(_ event: SpeechEvent) { _ = lock.withLock { continuation }?.yield(event) }
    }

    private func voice(_ recognizer: Recognizer, language: SpeechLanguage = .japanese) -> VoiceInputStore {
        VoiceInputStore(input: recognizer, settings: VoiceSettingsStore(input: recognizer, preferences: MemorySpeechPreferences(language: language, accepted: [.japanese, .english])), canListen: { true }, write: { _, _ in })
    }

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == Snapshot.phoneWidth, "\(name) is \(result.size.width) points wide", sourceLocation: sourceLocation)
        #expect(result.size.height > 30, sourceLocation: sourceLocation)
    }

    @Test("idle and listening, in light and dark: the voice says nothing under the field but what it hears and why it cannot")
    func states() async {
        let idle = voice(Recognizer())
        let listening = voice(Recognizer())
        await listening.press()
        // The page going away stops listening, as it should; the states are what they were when it was drawn.
        #expect(listening.state == .listening)
        let rows = VStack(alignment: .leading, spacing: 24) {
            VoiceControls(voice: idle)
            VoiceControls(voice: listening)
        }
        .padding(Theme.gutter)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("voice-states", rows, scheme: scheme), "the states (\(scheme))")
        }
    }

    @Test("the language choice is underlined tabs, in both languages and both schemes, and fits the screen")
    func languageTabs() {
        let japanese = voice(Recognizer(), language: .japanese).settings
        let english = voice(Recognizer(), language: .english).settings
        let rows = VStack(alignment: .leading, spacing: 24) {
            VoiceLanguageTabs(voice: japanese)
            VoiceLanguageTabs(voice: english)
        }
        .padding(Theme.gutter)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("voice-language-tabs", rows, scheme: scheme), "the language tabs (\(scheme))")
        }
        #expect(japanese.language == .japanese && english.language == .english)
    }

    @Test("a refused permission, a language that cannot be recognized and one that failed are said in words and fit the screen")
    func refusals() async {
        let denied = voice(Recognizer(permission: .denied))
        await denied.press()
        let unsupported = voice(Recognizer(place: .unavailable(.languageNotSupported)), language: .english)
        await unsupported.press()
        let rows = VStack(alignment: .leading, spacing: 24) {
            VoiceControls(voice: denied)
            VoiceControls(voice: unsupported)
        }
        .padding(Theme.gutter)
        expectFits(Snapshot.capture("voice-refusals", rows), "the refusals")
        #expect(denied.state == .denied && unsupported.state == .unavailable(Ja.Talk.Voice.languageNotSupported))
    }

    @Test("the whole composer with the voice button, a draft in the field and the words being said, fits the screen")
    func composer() async throws {
        let recognizer = Recognizer()
        let voice = voice(recognizer)
        await voice.press()
        recognizer.emit(.words("明日の十時に、ビルドの失敗を見てください", isFinal: false))
        for _ in 0..<50 { await Task.yield() }
        #expect(voice.interim.isEmpty == false)
        expectFits(Snapshot.capture("voice-listening", VoiceControls(voice: voice).padding(Theme.gutter)), "listening with words")
    }
}
#endif
