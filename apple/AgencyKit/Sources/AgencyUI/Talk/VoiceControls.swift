#if canImport(SwiftUI)
import AgencyModel
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// The mic of the composer's row: an icon that starts listening and, while it listens, stops it (and says so in the danger colour, by pulsing, and in its word).
struct VoiceMicButton: View {
    let voice: VoiceInputStore

    var body: some View {
        IconButton(name: .mic, word: voice.micWord) { Task { await voice.press() } }
            .foregroundStyle(voice.isListening ? Theme.danger : voice.settings.isSwitchedOff ? Color.secondary : Color.accentColor)
            .modifier(ListeningPulse(isListening: voice.isListening))
            .haptic(trigger: voice.isListening) { HapticMoment.listening(from: $0, to: $1) }
    }
}

/// The slow pulse of a mic that listens: its opacity eases down and up for as long as it listens. Under Reduce Motion it does not pulse and stands still.
struct ListeningPulse: ViewModifier {
    let isListening: Bool
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    @State private var isDim = false

    private var pulses: Bool { isListening && !reducesMotion }

    func body(content: Content) -> some View {
        content
            .opacity(pulses && isDim ? 0.4 : 1)
            .animation(pulses ? .easeInOut(duration: 0.8).repeatForever(autoreverses: true) : .default, value: isDim)
            .onChange(of: pulses, initial: true) { _, isPulsing in isDim = isPulsing }
    }
}

/// What the voice says while it listens and when it cannot, and the question before audio first leaves the device, asked here where the microphone was pressed. The
/// language and the choice of voice on or off are in the voice row of the settings, not here. The voice writes into the field and nothing else: there is no send here, and what is heard is shown apart
/// from the draft until it is written into it.
struct VoiceControls: View {
    @Bindable var voice: VoiceInputStore
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack(alignment: .leading, spacing: 6) { status }
        .modifier(AsksVoiceConsent(isAsking: voice.isAsking, agree: { Task { await voice.agree() } }, cancel: { voice.cancel() }))
        .moves(with: voice.state)
        .moves(with: voice.interim.isEmpty)
        // Another app, the background, the window closing or leaving the page: it stops and lets the audio go.
        .onDisappear { voice.leave() }
        .onChange(of: scenePhase) { _, phase in if phase != .active { voice.leave() } }
        .modifier(StopsWhenTheMacIsAway(voice: voice))
    }

    @ViewBuilder
    private var status: some View {
        switch voice.state {
        case .idle, .asking, .stopping:
            EmptyView()
        case .listening:
            Text(Ja.Talk.Voice.listening).font(.footnote).foregroundStyle(.secondary).wrapping().transition(.opacity)
            if !voice.interim.isEmpty {
                Text("\(Ja.Talk.Voice.heard) \(voice.interim)").font(.footnote).italic().foregroundStyle(.secondary).wrapping().transition(.opacity)
            }
        case .denied:
            Text(Ja.Talk.Voice.denied).font(.footnote).foregroundStyle(.secondary).wrapping().transition(.opacity)
        case .unavailable(let words), .failed(let words):
            Text(words).font(.footnote).foregroundStyle(.secondary).wrapping().transition(.opacity)
        }
    }
}

/// A Mac does not change the scene's phase when the screen sleeps or is locked, or when the user switches to another account or another app: it stops listening on
/// those, so that a recognition left on does not hear the room and write it into the draft.
private struct StopsWhenTheMacIsAway: ViewModifier {
    let voice: VoiceInputStore

    func body(content: Content) -> some View {
        #if os(macOS)
        content
            .onReceive(NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.screensDidSleepNotification)) { _ in voice.leave() }
            .onReceive(NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.sessionDidResignActiveNotification)) { _ in voice.leave() }
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in voice.leave() }
        #else
        content
        #endif
    }
}
#endif
