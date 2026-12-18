#if canImport(SwiftUI)
import SwiftUI

/// A bar that shows its whole (the owner's flat rules, agency#1538): a framed track from 0 to a named end with a tick at each quarter, the fill inside it, and a line for each limit
/// or intended value, named above it. A value past the end fills the frame and no more, so the bar is never wider than its track. The words of 0 and of the end stand under it,
/// the end heavier. A paler fill behind the first reaches to where something is expected to arrive (the pace of a window).
struct GaugeBar: View {
    /// A line inside the track at a fraction of the whole, with its name above the track.
    struct Mark: Equatable {
        let fraction: Double
        let name: String
        var color: Color = .primary
    }

    /// How much of the whole is filled, 0 to 1; more fills the frame, less than 0 nothing.
    let fraction: Double
    var fill: Color = .accentColor
    /// Where the pace reaches, 0 to 1, drawn as a paler fill under the first.
    var expected: Double?
    var marks: [Mark] = []
    /// The words of the track's start and its end.
    var start = "0"
    let end: String
    /// Whether the words of the start and the end stand under the track. A row of a split leaves them out where the bar above the rows names the end, so that the end is said once.
    var showsScale = true
    /// What VoiceOver reads for the whole bar.
    let spoken: String

    private static let trackHeight: CGFloat = 12
    private static let gap: CGFloat = 3
    private static let markOverhang: CGFloat = 6

    /// The rooms of the words above and under the track grow with the text, so that a name at a large text size is not clipped by the room it stands in.
    @ScaledMetric(relativeTo: .caption) private var namesHeight: CGFloat = 16
    @ScaledMetric(relativeTo: .caption) private var scaleHeight: CGFloat = GaugeScale.baseHeight

    static func clamped(_ value: Double) -> Double { min(max(value, 0), 1) }

    /// A mark may have no name here when the words beside the bar say what it is; room is kept above the track only for names.
    private var hasNames: Bool { marks.contains { !$0.name.isEmpty } }

    private var totalHeight: CGFloat { (hasNames ? namesHeight + Self.gap : 0) + Self.trackHeight + (showsScale ? Self.gap + scaleHeight : 0) }

    var body: some View {
        GeometryReader { proxy in
            VStack(alignment: .leading, spacing: Self.gap) {
                if hasNames { names(width: proxy.size.width).frame(height: namesHeight) }
                track(width: proxy.size.width).frame(height: Self.trackHeight)
                if showsScale { GaugeScale(start: start, end: end) }
            }
        }
        .frame(height: totalHeight)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
    }

    private func track(width: CGFloat) -> some View {
        let inner = max(width - 2, 0)
        return ZStack(alignment: .leading) {
            Rectangle().fill(.background)
            if let expected { Rectangle().fill(fill.opacity(0.35)).frame(width: inner * Self.clamped(expected)) }
            Rectangle().fill(fill).frame(width: inner * Self.clamped(fraction))
            ForEach([0.25, 0.5, 0.75], id: \.self) { quarter in
                Theme.hairline.frame(width: 1).offset(x: inner * quarter)
            }
        }
        .padding(1)
        .clipShape(RoundedRectangle(cornerRadius: Theme.barCorner))
        .overlay(RoundedRectangle(cornerRadius: Theme.barCorner).strokeBorder(Theme.gaugeFrame, lineWidth: 1))
        .overlay(alignment: .leading) {
            ForEach(Array(marks.enumerated()), id: \.offset) { _, mark in
                mark.color
                    .frame(width: 2, height: Self.trackHeight + 2 * Self.markOverhang)
                    .offset(x: width * Self.clamped(mark.fraction) - 1)
            }
        }
    }

    private func names(width: CGFloat) -> some View {
        ZStack(alignment: .leading) {
            ForEach(Array(marks.enumerated()).filter { !$0.element.name.isEmpty }, id: \.offset) { _, mark in
                let fraction = Self.clamped(mark.fraction)
                // Under the line, centered on it; at the edges the name leans inward so that it stays inside the bar's width.
                let anchor: CGFloat = fraction < 0.2 ? 0 : (fraction > 0.8 ? 1 : 0.5)
                Color.clear
                    .frame(maxWidth: .infinity)
                    .overlay(alignment: .leading) {
                        Text(mark.name)
                            .font(.caption)
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .fixedSize()
                            .alignmentGuide(.leading) { $0.width * anchor - width * fraction }
                    }
            }
        }
    }

}

/// The words of a bar's start and its end, the end heavier: under a bar, or once under several bars of one scale.
struct GaugeScale: View {
    static let baseHeight: CGFloat = 16
    var start = "0"
    let end: String
    @ScaledMetric(relativeTo: .caption) private var height: CGFloat = baseHeight

    var body: some View {
        HStack(spacing: 8) {
            Text(start)
            Spacer(minLength: 0)
            Text(end).fontWeight(.bold).foregroundStyle(.primary)
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .monospacedDigit()
        .frame(height: height)
    }
}
#endif
