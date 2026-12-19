#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The banners for what is new, at the top of the screen while the app is open. Tapping one goes where
/// it leads; the cross closes them all, and so does a drag upward, the way they came down. Nothing here scrolls sideways: a long text wraps.
public struct NewsBannerStack: View {
    private let banners: [NewsBanner]
    private let onOpen: (NewsBanner) -> Void
    private let onClose: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    /// How far the finger has moved the banners, upward negative.
    @State private var drag = 0.0

    public init(banners: [NewsBanner], onOpen: @escaping (NewsBanner) -> Void, onClose: @escaping () -> Void) {
        self.banners = banners
        self.onOpen = onOpen
        self.onClose = onClose
    }

    public var body: some View {
        Group {
            if !banners.isEmpty { stack }
        }
        .animation(settle, value: banners)
    }

    /// A spring that does not overshoot; under Reduce Motion the banners only fade.
    private var settle: Animation { reducesMotion ? .easeOut(duration: 0.2) : .spring(duration: 0.4, bounce: 0) }

    private var stack: some View {
        HStack(alignment: .top, spacing: 8) {
            VStack(spacing: 8) {
                ForEach(banners) { banner in
                    Button { onOpen(banner) } label: { row(banner) }
                        .buttonStyle(.plain)
                }
            }
            Button(action: onClose) {
                Image(systemName: "xmark.circle.fill").font(.title3).foregroundStyle(.secondary)
                    .frame(minWidth: Theme.minTarget, minHeight: Theme.minTarget)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Ja.News.close)
        }
        .padding(Theme.spacing)
        // A layer over the screens is told from them by its fill and a thin border, never a shadow.
        .background(.background, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
        .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
        .padding(.horizontal, Theme.gutter)
        .offset(y: drag)
        .gesture(swipe)
        .transition(reducesMotion ? .opacity : .move(edge: .top).combined(with: .opacity))
    }

    /// The banners follow a finger that drags them upward, and close when it lets go moving up; otherwise they settle back.
    private var swipe: some Gesture {
        DragGesture(minimumDistance: 12)
            .onChanged { drag = NewsBannerSwipe.offset(for: $0.translation.height) }
            .onEnded { value in
                if NewsBannerSwipe.dismisses(projectedEnd: value.predictedEndTranslation.height) { onClose() }
                withAnimation(settle) { drag = 0 }
            }
    }

    private func row(_ banner: NewsBanner) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: symbol(of: banner.kind)).foregroundStyle(Color.accentColor)
            Text(banner.text)
                .font(.subheadline.weight(.semibold))
                .multilineTextAlignment(.leading)
                .lineLimit(3)
                .wrapping()
        }
        .contentShape(Rectangle())
    }

    private func symbol(of kind: EventKind) -> String {
        switch kind {
        case .request: "tray.full"
        case .participant: "person.fill.questionmark"
        case .blocked: "exclamationmark.octagon"
        case .device: "iphone"
        case .decision: "checkmark.seal"
        }
    }
}
#endif
