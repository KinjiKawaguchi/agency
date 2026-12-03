#if canImport(SwiftUI)
import AgencyModel
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// The mic of the composer's row: an icon that starts listening and, while it listens, stops it (and says so in the danger colour and in its word).
struct VoiceMicButton: View {
    let voice: VoiceInputStore

    var body: some View {
        IconButton(name: .mic, word: voice.isListening ? Ja.Talk.Voice.stop : Ja.Talk.Voice.start) { Task { await voice.press() } }
            .foregroundStyle(voice.isListening ? Theme.danger : Color.accentColor)
    }
}

/// The language of the voice, and what it says while it listens, when it cannot, or when it needs the owner's word. The voice writes into the field and nothing
/// else: there is no send here, and what is heard is shown apart from the draft until it is written into it.
struct VoiceControls: View {
    @Bindable var voice: VoiceInputStore
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            languagePicker.font(.subheadline)
            status
        }
        // Another app, the background, the window closing or leaving the page: it stops and lets the audio go.
        .onDisappear { voice.leave() }
        .onChange(of: scenePhase) { _, phase in if phase != .active { voice.leave() } }
        .modifier(StopsWhenTheMacIsAway(voice: voice))
    }

    private var languagePicker: some View {
        Picker(Ja.Talk.Voice.language, selection: Binding(get: { voice.language }, set: { voice.choose($0) })) {
            ForEach(SpeechLanguage.allCases, id: \.self) { Text($0.name).tag($0) }
        }
        .pickerStyle(.menu)
        .labelsHidden()
        .accessibilityLabel(Ja.Talk.Voice.language)
        .disabled(voice.isListening || voice.state == .stopping)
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
        case .askingToUseServers:
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.Talk.Voice.consent).font(.footnote).wrapping()
                HStack(spacing: 8) {
                    Button(Ja.Talk.Voice.consentContinue) { voice.answerServers(accepting: true) }.buttonStyle(.borderedProminent)
                    Button(Ja.Talk.Voice.consentCancel) { voice.answerServers(accepting: false) }.buttonStyle(.bordered)
                }
                .font(.subheadline)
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
