#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A priority as an icon: "!" for the highest, three bars with 3, 2 or 1 of them dark for high, medium and low, and three light bars for deferred and none. Drawn from the priority the
/// node gave, and named for VoiceOver by the same words (`web/src/pages/org-chart/ui/tabs/tasks/icons.tsx`).
struct PriorityIcon: View {
    let priority: TicketPriority?
    @ScaledMetric(relativeTo: .caption) private var side: CGFloat = 16

    var body: some View {
        let level = UnitTaskItems.level(of: priority)
        Canvas { context, size in
            let scale = size.width / 16
            // The glyph's own rounding, drawn in its 16 point box: not a corner of the screen.
            let (squareRadius, barRadius) = (2 * scale, 0.6 * scale)
            func point(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * scale, y: y * scale) }
            if level >= 4 {
                context.fill(Path(roundedRect: CGRect(x: 1.5 * scale, y: 1.5 * scale, width: 13 * scale, height: 13 * scale), cornerRadius: squareRadius), with: .foreground)
                var stroke = Path()
                stroke.move(to: point(8, 4.2))
                stroke.addLine(to: point(8, 9.2))
                context.blendMode = .clear
                context.stroke(stroke, with: .color(.black), style: StrokeStyle(lineWidth: 1.8 * scale, lineCap: .round))
                context.fill(Path(ellipseIn: CGRect(x: 7 * scale, y: 10.7 * scale, width: 2 * scale, height: 2 * scale)), with: .color(.black))
            } else {
                for bar in 0..<3 {
                    let rect = CGRect(x: (2 + Double(bar) * 4.5) * scale, y: (10 - Double(bar) * 3.5) * scale, width: 3 * scale, height: (4 + Double(bar) * 3.5) * scale)
                    context.fill(Path(roundedRect: rect, cornerRadius: barRadius), with: .color(.primary.opacity(bar < max(0, level) ? 1 : 0.25)))
                }
            }
        }
        .frame(width: side, height: side)
        .foregroundStyle(.secondary)
        .accessibilityElement()
        .accessibilityLabel(Ja.UnitTasks.priorityOf(Ja.UnitTasks.priority(priority)))
    }
}

/// A task's state as an icon (hidden from VoiceOver where the word is written beside it): a dashed circle for the backlog, an empty one for next, a half one for work in progress, an
/// arrow for release and a check for done.
struct StateIcon: View {
    let state: TicketStatus
    var isDecorative = false
    @ScaledMetric(relativeTo: .caption) private var side: CGFloat = 16
    /// The 「?」 of a state the app does not know is half the icon's side, and grows with it.
    @ScaledMetric(relativeTo: .caption) private var questionSize: CGFloat = 8

    private var color: Color {
        switch state {
        case .done: .green
        case .inProgress: .accentColor
        case .backlog, .next, .release, .unknown: .secondary
        }
    }

    var body: some View {
        Canvas { context, size in
            let scale = size.width / 16
            func point(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * scale, y: y * scale) }
            let circle = Path(ellipseIn: CGRect(x: 2 * scale, y: 2 * scale, width: 12 * scale, height: 12 * scale))
            let line = StrokeStyle(lineWidth: 1.5 * scale, lineCap: .round, lineJoin: .round)
            switch state {
            case .backlog:
                context.stroke(circle, with: .foreground, style: StrokeStyle(lineWidth: 1.5 * scale, dash: [2.2 * scale, 2.2 * scale]))
            case .next, .unknown:
                context.stroke(circle, with: .foreground, style: line)
            case .inProgress:
                context.stroke(circle, with: .foreground, style: line)
                var half = Path()
                half.move(to: point(8, 2))
                half.addArc(center: point(8, 8), radius: 6 * scale, startAngle: .degrees(-90), endAngle: .degrees(90), clockwise: false)
                half.closeSubpath()
                context.fill(half, with: .foreground)
            case .release:
                context.stroke(circle, with: .foreground, style: line)
                var arrow = Path()
                arrow.move(to: point(8, 11))
                arrow.addLine(to: point(8, 5.5))
                arrow.move(to: point(5.5, 8))
                arrow.addLine(to: point(8, 5.5))
                arrow.addLine(to: point(10.5, 8))
                context.stroke(arrow, with: .foreground, style: line)
            case .done:
                context.fill(circle, with: .foreground)
                var check = Path()
                check.move(to: point(5.3, 8.2))
                check.addLine(to: point(7.1, 10))
                check.addLine(to: point(10.7, 6.2))
                context.blendMode = .clear
                context.stroke(check, with: .color(.black), style: line)
            }
        }
        .frame(width: side, height: side)
        .foregroundStyle(color)
        .overlay { if state == .unknown { Text("?").font(.system(size: questionSize, weight: .bold)).foregroundStyle(color) } }
        .accessibilityElement()
        .accessibilityHidden(isDecorative)
        .accessibilityLabel(Ja.UnitTasks.state(state))
    }
}
#endif
