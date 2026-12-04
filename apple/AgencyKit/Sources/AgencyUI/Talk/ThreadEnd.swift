#if canImport(SwiftUI)
import SwiftUI

/// Where the end of a conversation's thread stands in the scroll view that holds it, and how tall the scroll view is: the read mark waits for the end to be seen. A thread that
/// opens at its newest entry has its end in view at once; one that is scrolled up to read the earlier entries does not, and keeps its replies new.
enum ThreadEnd {
    /// The name of the scroll view's coordinate space, which the end is measured in.
    static let space = "conversationScroll"

    struct Top: PreferenceKey {
        static let defaultValue: CGFloat = .infinity
        static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
    }

    struct Viewport: PreferenceKey {
        static let defaultValue: CGFloat = 0
        static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
    }

    /// Whether a thread's end at `top` (from the top of the scroll view) is in a view of `height`.
    static func isInView(top: CGFloat, height: CGFloat) -> Bool {
        top.isFinite && height > 0 && top >= 0 && top < height
    }
}

/// The end of the thread, which takes no room: it reports where it stands.
struct ThreadEndMarker: View {
    var body: some View {
        Color.clear.frame(height: 1)
            .background(GeometryReader { geometry in Color.clear.preference(key: ThreadEnd.Top.self, value: geometry.frame(in: .named(ThreadEnd.space)).minY) })
            .accessibilityHidden(true)
    }
}

extension View {
    /// Tells `onChange` whether the thread's end is in view, from the marker's place and the height of this scroll view.
    func reportsThreadEnd(_ onChange: @escaping (Bool) -> Void) -> some View {
        modifier(ReportsThreadEnd(onChange: onChange))
    }
}

private struct ReportsThreadEnd: ViewModifier {
    let onChange: (Bool) -> Void
    @State private var top: CGFloat = .infinity
    @State private var height: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .coordinateSpace(name: ThreadEnd.space)
            .background(GeometryReader { geometry in Color.clear.preference(key: ThreadEnd.Viewport.self, value: geometry.size.height) })
            .onPreferenceChange(ThreadEnd.Top.self) { top = $0; report() }
            .onPreferenceChange(ThreadEnd.Viewport.self) { height = $0; report() }
    }

    private func report() { onChange(ThreadEnd.isInView(top: top, height: height)) }
}
#endif
