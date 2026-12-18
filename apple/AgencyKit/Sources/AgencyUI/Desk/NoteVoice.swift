#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

private struct NoteVoiceKey: EnvironmentKey {
    static let defaultValue: VoiceInputStore? = nil
}

extension EnvironmentValues {
    /// The voice that writes the note of the request that is open; `nil` where the app offers no voice, and the box then has no mic.
    var noteVoice: VoiceInputStore? {
        get { self[NoteVoiceKey.self] }
        set { self[NoteVoiceKey.self] = newValue }
    }
}

extension VoiceInputStore {
    /// The voice for the note of one request: it writes that request's draft and nothing else, and asks the store whether it may listen.
    @MainActor
    static func forNote(of itemID: String, in store: DeskStore, kit: VoiceKit) -> VoiceInputStore {
        VoiceInputStore(
            input: kit.input, settings: kit.settings, canListen: { [weak store] in store?.canDictate(into: itemID) == true },
            write: { [weak store] words, separator in store?.appendDictated(words, separator: separator, to: itemID) }, openSettings: kit.openSettings
        )
    }
}
#endif
