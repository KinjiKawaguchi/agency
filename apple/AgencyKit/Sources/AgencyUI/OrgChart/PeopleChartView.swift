#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The chart of people and agents the node works out: units as nested areas that fold, people and agents as nodes, and a line wherever one
/// reports to another. A head of several units is drawn in each of them, marked.
struct PeopleChartView: View {
    let drawing: ChartDrawing
    var onToggleFold: ((String) -> Void)?

    /// The room to the left of the nodes for the lines of "reports to".
    private static let gutter: CGFloat = 22

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !drawing.top.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text(Ja.OrgChart.People.noUnit).font(.caption).foregroundStyle(.secondary)
                    ForEach(drawing.top) { ChartNodeView(node: $0, isTeam: false) }
                }
            }
            ForEach(drawing.areas) { ChartAreaView(area: $0, onToggleFold: onToggleFold) }
        }
        .padding(.leading, Self.gutter)
        .coordinateSpace(name: ChartFrames.space)
        .backgroundPreferenceValue(ChartFrames.self) { frames in
            ChartLinesView(lines: drawing.lines, frames: frames)
        }
    }
}

/// An area: the unit's header (its name, what it holds and what waits in it) and, unless it is folded, its nodes and the areas in it.
struct ChartAreaView: View {
    let area: ChartArea
    var onToggleFold: ((String) -> Void)?

    var body: some View {
        let text = ChartAreaText(area)
        VStack(alignment: .leading, spacing: 8) {
            header(text)
            if !area.isFolded {
                if area.nodes.isEmpty, area.children.isEmpty { Text(Ja.OrgChart.People.noHead).font(.footnote).foregroundStyle(.secondary) }
                ForEach(area.nodes) { ChartNodeView(node: $0, isTeam: text.isTeam) }
                // A nested area holds areas of its own: the view names itself through a type that hides the recursion.
                AnyView(ForEach(area.children) { ChartAreaView(area: $0, onToggleFold: onToggleFold) })
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.primary.opacity(area.depth.isMultiple(of: 2) ? 0.03 : 0.05), in: RoundedRectangle(cornerRadius: Theme.corner))
        .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline, style: StrokeStyle(lineWidth: 1, dash: text.isTeam ? [] : [4, 3])))
    }

    private func header(_ text: ChartAreaText) -> some View {
        let label = area.isFolded ? Ja.OrgChart.People.unfold(area.unit.label) : Ja.OrgChart.People.fold(area.unit.label)
        return Button { onToggleFold?(area.unit.id) } label: {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: area.isFolded ? "chevron.right" : "chevron.down").font(.caption.weight(.bold)).foregroundStyle(.secondary).frame(width: 12).padding(.top, 4)
                VStack(alignment: .leading, spacing: 3) {
                    Text(area.unit.label).font(.headline).multilineTextAlignment(.leading).wrapping()
                    HStack(spacing: 6) {
                        if text.isTeam { Tag(text: Ja.OrgChart.team, color: .secondary) }
                        Text(text.holds).font(.caption).foregroundStyle(.secondary)
                    }
                    if let waiting = text.waiting { Text(waiting).font(.footnote.weight(.semibold)).foregroundStyle(Color.accentColor).wrapping() }
                    if let lead = text.runtimeLead { Text(lead).font(.caption).foregroundStyle(Theme.warning).wrapping() }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(text.summary)
        .accessibilityHint(label)
    }
}

/// A person or an agent: a face, a name, what it is and the marks it carries; where it reports to is the line, and a sentence for a reader that
/// does not see the line.
struct ChartNodeView: View {
    let node: ChartNode
    let isTeam: Bool

    var body: some View {
        let text = ChartNodeText(node, isTeam: isTeam)
        HStack(alignment: .top, spacing: 8) {
            Face(label: node.member.label, kind: node.member.kind == .agent ? .agent : .human, size: .small)
            VStack(alignment: .leading, spacing: 3) {
                Text(node.member.label).font(.subheadline.weight(.semibold)).multilineTextAlignment(.leading).wrapping()
                if let caption = text.caption { Text(caption).font(.caption).foregroundStyle(.secondary) }
                if !text.marks.isEmpty {
                    FlowLine(spacing: 6) { ForEach(text.marks, id: \.self) { Tag(text: $0, color: $0 == text.marks.first ? .accentColor : .secondary) } }
                }
            }
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(white: 0.5).opacity(0.001))
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.hairline, lineWidth: 1))
        .background(GeometryReader { geometry in
            Color.clear.preference(key: ChartFrames.self, value: [node.id: geometry.frame(in: .named(ChartFrames.space))])
        })
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(([node.member.label, text.caption] + text.marks + [text.reportsTo]).compactMap { $0 }.joined(separator: "、"))
    }
}

/// Where each node is drawn, in the chart's own space, for the lines to join them.
struct ChartFrames: PreferenceKey {
    static let space = "org-chart-people"
    static var defaultValue: [String: CGRect] { [:] }
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

/// The lines of "reports to": from the one who reports (a dot) along the left of the nodes to the one they report to.
struct ChartLinesView: View {
    let lines: [ChartLine]
    let frames: [String: CGRect]

    var body: some View {
        Canvas { context, _ in
            for (index, line) in lines.enumerated() {
                guard let from = frames[line.from], let to = frames[line.to] else { continue }
                let x = min(from.minX, to.minX) - 6 - CGFloat(index % 4) * 4
                var path = Path()
                path.move(to: CGPoint(x: from.minX, y: from.midY))
                path.addLine(to: CGPoint(x: x, y: from.midY))
                path.addLine(to: CGPoint(x: x, y: to.midY))
                path.addLine(to: CGPoint(x: to.minX, y: to.midY))
                context.stroke(path, with: .color(.secondary.opacity(0.7)), lineWidth: 1.5)
                context.fill(Path(ellipseIn: CGRect(x: from.minX - 3, y: from.midY - 3, width: 6, height: 6)), with: .color(.secondary))
            }
        }
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}
#endif
