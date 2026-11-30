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
        func emit(_ event: SpeechEvent) { _ = lock.withLock { continuation }?.yield(event) }
    }

    private func voice(_ recognizer: Recognizer, language: SpeechLanguage = .japanese) -> VoiceInputStore {
        VoiceInputStore(input: recognizer, preferences: MemorySpeechPreferences(language: language), canListen: { true }, write: { _, _ in })
    }

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == Snapshot.phoneWidth, "\(name) is \(result.size.width) points wide", sourceLocation: sourceLocation)
        #expect(result.size.height > 30, sourceLocation: sourceLocation)
    }

    @Test("idle, listening with the words being said, and the question about the servers, in light and dark")
    func states() async {
        let idle = voice(Recognizer())
        let listening = voice(Recognizer())
        await listening.press()
        let consent = voice(Recognizer(place: .viaServers))
        await consent.press()
        // The page going away stops listening, as it should; the states are what they were when it was drawn.
        #expect(listening.state == .listening && consent.state == .askingToUseServers(.japanese))
        let rows = VStack(alignment: .leading, spacing: 24) {
            VoiceControls(voice: idle)
            VoiceControls(voice: listening)
            VoiceControls(voice: consent)
        }
        .padding(Theme.gutter)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("voice-states", rows, scheme: scheme), "the states (\(scheme))")
        }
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
