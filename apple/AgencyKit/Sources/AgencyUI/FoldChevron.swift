#if canImport(SwiftUI)
import SwiftUI

/// The mark of something that folds: one chevron that turns a quarter turn as it opens, with the spring; under Reduce Motion it turns at once. It is decoration: the button around it says what it does.
struct FoldChevron: View {
    let isOpen: Bool
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    var body: some View {
        Image(systemName: "chevron.right")
            .font(.footnote.weight(.semibold))
            .rotationEffect(.degrees(isOpen ? 90 : 0))
            .animation(Motion.scroll(reducesMotion: reducesMotion), value: isOpen)
            .accessibilityHidden(true)
    }
}
#endif
