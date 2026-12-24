#if canImport(SwiftUI)
import SwiftUI
#if os(iOS)
import UIKit
#endif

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
            .overlay { LongPressCatcher { isShown = true }.accessibilityHidden(true) }
            .popover(isPresented: $isShown, arrowEdge: .bottom) {
                Text(words).font(.footnote).padding(.horizontal, 12).padding(.vertical, 8).presentationCompactAdaptation(.popover)
            }
    }
    #else
    func body(content: Content) -> some View { content.help(words) }
    #endif
}

#if os(iOS)
/// A long press found by UIKit's own recognizer, which a scroll view's pan cancels as soon as the finger moves: a press on it never keeps the list under it from scrolling.
private struct LongPressCatcher: UIViewRepresentable {
    let action: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(action: action) }

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        view.addGestureRecognizer(UILongPressGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.pressed(_:))))
        return view
    }

    func updateUIView(_ view: UIView, context: Context) { context.coordinator.action = action }

    @MainActor
    final class Coordinator: NSObject {
        var action: () -> Void

        init(action: @escaping () -> Void) { self.action = action }

        @objc func pressed(_ recognizer: UILongPressGestureRecognizer) {
            if recognizer.state == .began { action() }
        }
    }
}
#endif
#endif
