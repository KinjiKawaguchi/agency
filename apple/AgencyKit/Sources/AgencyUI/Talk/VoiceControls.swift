#if canImport(SwiftUI)
import AgencyModel
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// The mic of the composer's row: an icon that starts listening and, while it listens, stops it (and says so in the danger colour and in its word).
struct VoiceMicButton: View {
    let voice: VoiceInputStore

    /// What the microphone does now: starts listening, stops it, or (voice off) shows the settings where it is switched on.
    private var word: String {
        if voice.isListening { return Ja.Talk.Voice.stop }
        return voice.settings.isOn ? Ja.Talk.Voice.start : Ja.Talk.Voice.off
    }

    var body: some View {
        IconButton(name: .mic, word: word) { Task { await voice.press() } }
            .foregroundStyle(voice.isListening ? Theme.danger : voice.settings.isOn ? Color.accentColor : Color.secondary)
    }
}

/// What the voice says while it listens and when it cannot. The language, the choice of voice on or off and the agreement to send the audio to the platform maker's
/// servers are in the voice row of the settings, not here. The voice writes into the field and nothing else: there is no send here, and what is heard is shown apart
/// from the draft until it is written into it.
struct VoiceControls: View {
    @Bindable var voice: VoiceInputStore
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack(alignment: .leading, spacing: 6) { status }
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
            Text(Ja.Talk.Voice.listening).font(.footnote).foregroundStyle(.secondary).wrapping()
            if !voice.interim.isEmpty {
                Text("\(Ja.Talk.Voice.heard) \(voice.interim)").font(.footnote).italic().foregroundStyle(.secondary).wrapping()
            }
        case .denied:
            Text(Ja.Talk.Voice.denied).font(.footnote).foregroundStyle(.secondary).wrapping()
        case .unavailable(let words), .failed(let words):
            Text(words).font(.footnote).foregroundStyle(.secondary).wrapping()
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
