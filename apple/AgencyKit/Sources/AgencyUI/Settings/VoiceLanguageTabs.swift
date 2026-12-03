#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The choice of the language voice input listens in, as underlined tabs like every other switch between values (the owner's flat rules, agency#1538).
public struct VoiceLanguageTabs: View {
    let voice: VoiceSettingsStore

    public init(voice: VoiceSettingsStore) { self.voice = voice }

    public var body: some View {
        UnderlineTabs(
            items: SpeechLanguage.allCases, title: \.name, label: Ja.Settings.Voice.language,
            selection: Binding(get: { voice.language }, set: { voice.choose($0) })
        )
    }
}
#endif
