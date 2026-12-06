#if canImport(SwiftUI)
import SwiftUI

/// The end of a conversation's thread: a point a screen can ask whether it is in the visible part of the list. A thread that opens at its newest entry has it on the screen at once; one that is
/// scrolled up leaves it off the screen, so that the replies below stay new until they have been in view.
struct ConversationEnd: View {
    static let space = "conversation-scroll"

    var body: some View {
        Color.clear
            .frame(height: 1)
            .background(GeometryReader { proxy in Color.clear.preference(key: EndTop.self, value: proxy.frame(in: .named(Self.space)).minY) })
            .accessibilityHidden(true)
    }
}

private struct EndTop: PreferenceKey {
    static let defaultValue: CGFloat? = nil
    static func reduce(value: inout CGFloat?, nextValue: () -> CGFloat?) { value = nextValue() ?? value }
}

private struct ViewportHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

private struct ReportsEnd: ViewModifier {
    @Binding var isOnScreen: Bool
    @State private var top: CGFloat?
    @State private var height: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .coordinateSpace(name: ConversationEnd.space)
            .background(GeometryReader { proxy in Color.clear.preference(key: ViewportHeight.self, value: proxy.size.height) })
            .onPreferenceChange(EndTop.self) { top = $0; update() }
            .onPreferenceChange(ViewportHeight.self) { height = $0; update() }
    }

    private func update() {
        guard let top, height > 0 else { return }
        let isIn = top <= height
        if isIn != isOnScreen { isOnScreen = isIn }
    }
}

extension View {
    /// Tells whether the `ConversationEnd` inside this scroll view is in its visible part.
    func reportsEnd(isOnScreen: Binding<Bool>) -> some View { modifier(ReportsEnd(isOnScreen: isOnScreen)) }
}
#endif
