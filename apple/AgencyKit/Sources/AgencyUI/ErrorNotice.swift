#if canImport(SwiftUI)
import SwiftUI

/// What went wrong with what the person typed, as a notice (a rule at its left in the failure's colour, the words in the primary colour). VoiceOver is told when it appears or its words
/// change, since nothing else moves the focus to it. The screen that shows it takes it away as soon as it no longer holds.
public struct ErrorNotice: View {
    private let words: String

    public init(_ words: String) { self.words = words }

    public var body: some View {
        Text(words)
            .font(.subheadline)
            .wrapping()
            .notice(Theme.danger)
            .onAppear { AccessibilityNotification.Announcement(words).post() }
            .onChange(of: words) { _, changed in AccessibilityNotification.Announcement(changed).post() }
    }
}
#endif
