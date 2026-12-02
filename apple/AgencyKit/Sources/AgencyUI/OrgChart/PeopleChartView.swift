#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The chart of people and agents the node works out: units as nested areas that fold, people and agents as nodes, and a line wherever one
/// reports to another. A head of several areas is drawn in each of them.
struct PeopleChartView: View {
    let drawing: ChartDrawing
    /// How a card reaches a conversation with its agent; `nil` offers none.
    var talking: ChartTalking?
    /// The screens linked from the heading of the team the chart is rooted at; `nil` offers none.
    var screenLinks: ChartScreenLinks?
    /// The org the chart is of; the focused team's links need it.
    var org: String?
    var onToggleFold: ((String) -> Void)?
    var onFoldAll: ((Bool) -> Void)?
    /// Roots the chart at a unit.
    var onFocus: ((String) -> Void)?

    /// The room to the left of the nodes for the lines of "reports to".
    private static let gutter: CGFloat = 22

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !drawing.foldable.isEmpty, let onFoldAll { folding(onFoldAll) }
            VStack(alignment: .leading, spacing: 8) {
                rootHeading
                if drawing.isEmpty {
                    Text(Ja.OrgChart.People.empty).font(.subheadline).foregroundStyle(.secondary).wrapping()
                }
                ForEach(drawing.orgNodes) { ChartNodeView(node: $0, talking: talking) }
                ForEach(drawing.areas) { ChartAreaView(area: $0, talking: talking, onToggleFold: onToggleFold, onFocus: onFocus) }
            }
        }
        .padding(.leading, Self.gutter)
        .coordinateSpace(name: ChartFrames.space)
        .backgroundPreferenceValue(ChartFrames.self) { frames in
            ChartLinesView(lines: drawing.lines, frames: frames)
        }
    }

    /// The links on the heading of the team the chart is rooted at; `nil` for the org, a department, and when none is offered.
    private func teamLinks(_ text: ChartAreaText) -> ChartScreenLinksView? {
        guard text.isTeam, let screenLinks, let org, let unit = drawing.root.unit else { return nil }
        return ChartScreenLinksView(links: screenLinks, scope: TeamScope(org: org, team: unit.id))
    }

    /// What the chart is rooted at: the org, or the unit it is focused on, which is always open and has no fold button. The screens a team is reached from are links here.
    @ViewBuilder
    private var rootHeading: some View {
        if let text = ChartAreaText(drawing.root) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Tag(text: text.kind, color: .secondary)
                    Text(drawing.root.label).font(.headline).wrapping()
                }
                Text(text.head).font(.caption).foregroundStyle(.secondary).wrapping()
                Text(text.holds).font(.caption).foregroundStyle(.secondary).wrapping()
                if let waiting = text.waiting { Text(waiting).font(.footnote.weight(.semibold)).foregroundStyle(Color.accentColor).wrapping() }
                if let lead = text.runtimeLead { Text(lead).font(.caption).foregroundStyle(Theme.warning).wrapping() }
                if let links = teamLinks(text) { links.padding(.top, 4) }
            }
            .accessibilityElement(children: teamLinks(text) != nil ? .contain : .ignore)
            .accessibilityLabel(text.summary)
        } else {
            HStack(spacing: 6) {
                Text(Ja.OrgChart.organization).font(.caption).foregroundStyle(.secondary)
                Text(drawing.orgLabel).font(.headline).wrapping()
            }
        }
    }

    private func folding(_ onFoldAll: @escaping (Bool) -> Void) -> some View {
        HStack(spacing: 8) {
            Button(Ja.OrgChart.People.foldAll) { onFoldAll(true) }.disabled(drawing.isAllFolded)
            Button(Ja.OrgChart.People.unfoldAll) { onFoldAll(false) }.disabled(drawing.isNoneFolded)
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
    }
}

/// An area: the unit's header (its kind and name, its head, what it holds and what waits in it) and, unless it is folded, its nodes and the areas in it.
struct ChartAreaView: View {
    let area: ChartArea
    var talking: ChartTalking?
    var onToggleFold: ((String) -> Void)?
    var onFocus: ((String) -> Void)?

    var body: some View {
        let text = ChartAreaText(area)
        VStack(alignment: .leading, spacing: 8) {
            header(text)
            if !area.isFolded {
                ForEach(area.nodes) { ChartNodeView(node: $0, talking: talking) }
                // A nested area holds areas of its own: the view names itself through a type that hides the recursion.
                AnyView(ForEach(area.children) { ChartAreaView(area: $0, talking: talking, onToggleFold: onToggleFold, onFocus: onFocus) })
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.primary.opacity(area.depth.isMultiple(of: 2) ? 0.03 : 0.05), in: RoundedRectangle(cornerRadius: Theme.panelCorner))
        .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline, style: StrokeStyle(lineWidth: 1, dash: text.isTeam ? [] : [4, 3])))
    }

    /// The header: the chevron folds the unit, and the rest roots the chart at it.
    private func header(_ text: ChartAreaText) -> some View {
        HStack(alignment: .top, spacing: 0) {
            foldButton
            focusLink(text)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(GeometryReader { geometry in
            Color.clear.preference(key: ChartFrames.self, value: [ChartDrawing.header(area.unit.id): geometry.frame(in: .named(ChartFrames.space))])
        })
    }

    /// The chevron, a target of its own: a unit with nothing in it has none, and keeps the room.
    @ViewBuilder
    private var foldButton: some View {
        let chevron = Image(systemName: area.isFolded ? "chevron.right" : "chevron.down").font(.caption.weight(.bold)).foregroundStyle(.secondary)
            .frame(width: 32, height: 44)
        if area.isFoldable {
            Button { onToggleFold?(area.unit.id) } label: { chevron.contentShape(Rectangle()) }
                .buttonStyle(.plain)
                .accessibilityLabel(area.isFolded ? Ja.OrgChart.People.unfold(area.unit.label) : Ja.OrgChart.People.fold(area.unit.label))
        } else {
            chevron.opacity(0).accessibilityHidden(true)
        }
    }

    /// What the unit is and holds; a tap roots the chart at it. A drawing without the way to do so (a rendering) shows it as it is.
    @ViewBuilder
    private func focusLink(_ text: ChartAreaText) -> some View {
        let content = VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 6) {
                Tag(text: text.kind, color: .secondary)
                Text(area.unit.label).font(.headline).multilineTextAlignment(.leading).wrapping()
            }
            Text(text.head).font(.caption).foregroundStyle(.secondary).wrapping()
            Text(text.holds).font(.caption).foregroundStyle(.secondary).wrapping()
            if let waiting = text.waiting { Text(waiting).font(.footnote.weight(.semibold)).foregroundStyle(Color.accentColor).wrapping() }
            if let lead = text.runtimeLead { Text(lead).font(.caption).foregroundStyle(Theme.warning).wrapping() }
        }
        .padding(.vertical, 4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
        if let onFocus {
            Button { onFocus(area.unit.id) } label: { content }.buttonStyle(.plain).accessibilityLabel(text.summary)
        } else {
            content.accessibilityElement(children: .ignore).accessibilityLabel(text.summary)
        }
    }
}

/// A person or an agent: a face, a name, what they are here and the marks they carry; who they report to is the line, and a sentence for a reader that
/// does not see the line.
struct ChartNodeView: View {
    let node: ChartNode
    var talking: ChartTalking?

    var body: some View {
        let text = ChartNodeText(node)
        HStack(alignment: .top, spacing: 8) {
            Face(label: node.member.label, kind: node.member.kind == .agent ? .agent : .human, size: .small)
            VStack(alignment: .leading, spacing: 3) {
                Text(node.member.label).font(.subheadline.weight(.semibold)).multilineTextAlignment(.leading).wrapping()
                if let role = text.role { Text(role).font(.caption).foregroundStyle(node.role == nil ? Color.secondary : Color.accentColor) }
                if let also = text.alsoHeads { Tag(text: also, color: .secondary) }
                ForEach(text.notes, id: \.self) { Text($0).font(.caption).foregroundStyle(.secondary).wrapping() }
                if let target = talking?.target(for: node), let talking {
                    TalkToButton(agentLabel: node.member.label) { talking.entry.open(target) }.padding(.top, 2)
                }
            }
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .opacity(node.isCopy ? 0.85 : 1)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
        .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline, style: StrokeStyle(lineWidth: 1, dash: node.isCopy ? [3, 2] : [])))
        .background(GeometryReader { geometry in
            Color.clear.preference(key: ChartFrames.self, value: [ChartDrawing.card(node.id): geometry.frame(in: .named(ChartFrames.space))])
        })
        .accessibilityElement(children: talking?.target(for: node) == nil ? .ignore : .contain)
        .accessibilityLabel(text.summary(of: node))
    }
}

/// The way from the cards of one org's chart to a conversation: only an agent the node's list names as the org's agent has the button, and a copy of a head
/// drawn in another area has none (the one where they sit has it).
struct ChartTalking {
    let entry: TalkEntry
    let org: String

    func target(for node: ChartNode) -> TalkTarget? {
        guard node.member.kind == .agent, !node.isCopy else { return nil }
        return entry.target(orgAgent: node.member.id, in: org)
    }
}

/// Where each node and each unit's header is drawn, in the chart's own space, for the lines to join them.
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
