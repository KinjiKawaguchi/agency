#if canImport(SwiftUI)
import SwiftUI

/// What the node says while an agent has not answered yet, with a dot that pulses beside it: the pulse says that the conversation is alive and waiting. Under Reduce Motion the dot stands still.
struct WaitingLine: View {
    let text: String
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    @State private var isDim = false

    var body: some View {
        HStack(spacing: 8) {
            Circle().fill(Color.accentColor).frame(width: 8, height: 8)
                .opacity(isDim ? 0.3 : 1)
                .animation(reducesMotion ? nil : .easeInOut(duration: 0.9).repeatForever(autoreverses: true), value: isDim)
                .accessibilityHidden(true)
            Text(text).font(.footnote).foregroundStyle(.secondary).wrapping()
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, Theme.gutter).padding(.top, 8)
        .onAppear { isDim = !reducesMotion }
    }
}
#endif
