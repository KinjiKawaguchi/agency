#if canImport(SwiftUI)
import SwiftUI

/// The button of an action that sits in a line of words: a small capsule to read, and a hit area of at least 44 points around it, so that the words stay light and the finger still
/// finds them. A destructive action says so by its colour, as the system's role would.
struct SmallActionStyle: ButtonStyle {
    var isDestructive = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.footnote.weight(.semibold))
            .foregroundStyle(isDestructive ? Theme.danger : Color.accentColor)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Capsule().fill(Theme.card))
            .opacity(configuration.isPressed ? 0.55 : 1)
            .frame(minHeight: Theme.minTarget)
            .contentShape(Rectangle())
    }
}
#endif
