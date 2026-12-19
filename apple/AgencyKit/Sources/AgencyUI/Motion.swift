#if canImport(SwiftUI)
import SwiftUI

/// How things move: a spring with no bounce, which carries on from where a view is when it is interrupted, and under Reduce Motion a fade only.
enum Motion {
    /// The spring of every change of layout and of every scroll the app makes by itself.
    static let spring = Animation.spring(duration: 0.35, bounce: 0)
    /// A short cross-fade, for a view that is swapped for another and for every change under Reduce Motion.
    static let fade = Animation.easeInOut(duration: 0.2)

    static func animation(reducesMotion: Bool) -> Animation { reducesMotion ? fade : spring }

    /// The animation of a scroll the app makes by itself: the spring, and none under Reduce Motion.
    static func scroll(reducesMotion: Bool) -> Animation? { reducesMotion ? nil : spring }
}

private struct MovesWith<Value: Equatable>: ViewModifier {
    let value: Value
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    func body(content: Content) -> some View {
        content.animation(Motion.animation(reducesMotion: reducesMotion), value: value)
    }
}

extension View {
    /// Animates what a change of `value` makes appear, leave or move: with the spring, or by fading under Reduce Motion. The things that come and go say `.transition(.opacity)`.
    func moves<Value: Equatable>(with value: Value) -> some View { modifier(MovesWith(value: value)) }
}
#endif
