#if canImport(SwiftUI)
import Observation
import SwiftUI

/// Whether a text field of the inbox has the focus. The inbox's keys are single letters and digits, which are the text while the owner writes, so none is bound then.
@MainActor
@Observable
final class TypingState {
    var isTyping = false
}

private struct TypingStateKey: EnvironmentKey {
    static let defaultValue: TypingState? = nil
}

extension EnvironmentValues {
    var typing: TypingState? {
        get { self[TypingStateKey.self] }
        set { self[TypingStateKey.self] = newValue }
    }
}

extension View {
    /// Tells the inbox that a text field has the focus while `isFocused` is true, and that it has not once the field is gone.
    func reportsTyping(_ isFocused: Bool, to typing: TypingState?) -> some View {
        onChange(of: isFocused, initial: true) { _, now in typing?.isTyping = now }
            .onDisappear { if isFocused { typing?.isTyping = false } }
    }
}
#endif
