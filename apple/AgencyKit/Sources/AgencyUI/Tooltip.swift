#if canImport(SwiftUI)
import SwiftUI

extension View {
    /// Says what a mark with no words beside it means: on hover on the Mac, and in a small bubble over it on a long press on the iPhone and the iPad. It is for the eye only, so
    /// whoever uses it gives the view its label for the screen reader too.
    func tooltip(_ words: String) -> some View { modifier(Tooltip(words: words)) }
}

private struct Tooltip: ViewModifier {
    let words: String

    #if os(iOS)
    @State private var isShown = false

    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .onLongPressGesture { isShown = true }
            .popover(isPresented: $isShown, arrowEdge: .bottom) {
                Text(words).font(.footnote).padding(.horizontal, 12).padding(.vertical, 8).presentationCompactAdaptation(.popover)
            }
    }
    #else
    func body(content: Content) -> some View { content.help(words) }
    #endif
}
#endif
