#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

extension View {
    /// A plain cover over the numbers whenever the iPhone app is not in front, so that what the system keeps of the screen for the
    /// app switcher shows none of them. The Mac keeps no such picture and draws none.
    func coveredWhenInactive() -> some View { modifier(InactiveCover()) }
}

private struct InactiveCover: ViewModifier {
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content.overlay { if isCovered { OutcomesCover() } }
    }

    private var isCovered: Bool {
        #if os(iOS)
        scenePhase != .active
        #else
        false
        #endif
    }
}

/// A plain page over the numbers: the name of the page and a lock, nothing of them.
private struct OutcomesCover: View {
    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: "lock").font(.largeTitle).accessibilityHidden(true)
            Text(Ja.Outcomes.title).font(.headline)
        }
        .foregroundStyle(.secondary)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(.background)
    }
}
#endif
