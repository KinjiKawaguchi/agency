#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The tree of an org's units, whole and as deep as the org is. Each level steps right by the same width; as the list scrolls into a deep branch the tree slides left with it, so
/// that the row being read stays near the left edge, and the units above it that slid out of sight stay on top, up to three, with a line for the levels above those. Many
/// children of one unit come a page at a time. The rows are the model's (`UnitLayout`); this view only draws them and reads which row is at the top.
struct UnitTreeView: View {
    /// The step one level makes to the right.
    static let indent: CGFloat = 20
    /// The room of the button that folds a unit, which the rows without one keep so that names stand in line.
    static let foldWidth: CGFloat = 28
    private static let space = "unit-tree"

    let tree: UnitTree
    let rows: [UnitRow]
    let selected: String?
    /// A unit to bring into view when it changes: the one whose page was just left.
    var reveal: String?
    let isReadingStates: Bool
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    /// Whether the node says to mark the unit with "!": a plugin of the unit breaks a rule it keeps.
    var isMarked: (String) -> Bool = { _ in false }
    /// What stands under the rows and slides with no row: the versions the org's nodes hold. `nil` draws none.
    var footer: AnyView?
    let onSelect: (String) -> Void
    let onToggleFold: (String) -> Void
    let onShowMore: (String) -> Void
    /// Opens the page of a member.
    let onOpenMember: (UnitMember) -> Void
    let onTalk: (TalkableAgent) -> Void

    /// The row at the top of the list as of the last measure: its unit, and whether the unit is on the row's own way.
    @State private var reading: Reading?
    /// How far the tree has slid left for the row at the top: the model's shift for its depth.
    @State private var shift: CGFloat = 0
    @ScaledMetric(relativeTo: .caption) private var stackLine: CGFloat = 20

    private struct Reading: Equatable {
        let unit: String
        let isOnItsUnitsWay: Bool
        let depth: Int
    }

    /// The units above the row being read: its own ancestors, and for a member or a "show more" row the unit it stands in too.
    private func path(of unit: String, isOnItsUnitsWay: Bool) -> [ChartUnit] {
        let way = tree.pathOf(unit)
        return isOnItsUnitsWay ? way : Array(way.dropLast())
    }

    /// How tall the stack is when `row` is the first below it: a line for each ancestor shown and one for those that are hidden, and a little room under the last.
    private func stackHeight(for row: UnitRow) -> CGFloat {
        let stack = UnitLayout.stack(of: path(of: row.unit, isOnItsUnitsWay: row.isOnItsUnitsWay))
        let lines = stack.shown.count + (stack.hiddenUpTo == nil ? 0 : 1)
        return lines == 0 ? 0 : CGFloat(lines) * stackLine + 5
    }

    /// The width and height come from the geometry of the list itself, so that the first layout has them: nothing waits for a state to be set before it is drawn.
    var body: some View {
        GeometryReader { geometry in
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        canvas(width: geometry.size.width)
                        footer
                    }
                }
                .coordinateSpace(name: Self.space)
                .onPreferenceChange(RowFramesKey.self) { read($0) }
                .onChange(of: reveal) { _, unit in if let unit { proxy.scrollTo("unit:\(unit)") } }
                .overlay(alignment: .top) { stack(proxy, height: geometry.size.height) }
            }
        }
    }

    /// The rows, as wide as the screen plus how far the tree has slid, so that what stands at the right edge (a talk bubble) is not pushed out of sight by the slide.
    private func canvas(width: CGFloat) -> some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                view(of: row)
                    .background(alignment: .leading) { UnitGuides(depth: row.depth) }
                    .background(GeometryReader { geometry in
                        let frame = geometry.frame(in: .named(Self.space))
                        Color.clear.preference(key: RowFramesKey.self, value: [index: RowFrame(minY: frame.minY, maxY: frame.maxY)])
                    })
                    .transition(.opacity)
                    .id(row.id)
            }
        }
        .frame(width: width + shift, alignment: .leading)
        .offset(x: -shift)
        .frame(width: width, alignment: .leading)
        .clipped()
        // The tree slides sideways with the spring, and does not under Reduce Motion: sideways motion during a vertical scroll is what that setting is for. The rows that a fold shows or hides come and go with it.
        .animation(Motion.scroll(reducesMotion: reducesMotion), value: shift)
        .moves(with: rows.map(\.id))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.OrgUnits.treeLabel)
    }

    @ViewBuilder
    private func view(of row: UnitRow) -> some View {
        switch row {
        case .unit(let id, let depth, let hasChildren, let isOpen):
            if let unit = tree.units[id] {
                UnitNodeRow(
                    unit: unit, depth: depth, hasChildren: hasChildren, isOpen: isOpen, isSelected: selected == id, isMarked: isMarked(id),
                    onSelect: { onSelect(id) }, onToggleFold: { onToggleFold(id) }
                )
            }
        case .member(let member, let depth):
            UnitMemberRow(member: member, depth: depth, isReadingStates: isReadingStates, onOpen: { onOpenMember(member) }, onTalk: onTalk)
        case .seat(let seat, let depth):
            UnitSeatRow(seat: seat, depth: depth)
        case .more(let parent, let depth, let rest):
            UnitMoreRow(depth: depth, rest: rest) { onShowMore(parent) }
        }
    }

    /// The units above the row at the top, which scroll the list to the one touched.
    @ViewBuilder
    private func stack(_ proxy: ScrollViewProxy, height: CGFloat) -> some View {
        if let reading {
            let above = UnitLayout.stack(of: path(of: reading.unit, isOnItsUnitsWay: reading.isOnItsUnitsWay))
            if !above.shown.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    if let upTo = above.hiddenUpTo {
                        line(Ja.OrgUnits.moreAbove(above.hidden), indent: 0, proxy: proxy, height: height, to: upTo.id)
                    }
                    ForEach(Array(above.shown.enumerated()), id: \.element.id) { index, unit in
                        line((index == 0 ? "" : "└ ") + unit.label, indent: CGFloat(index) * 10, proxy: proxy, height: height, to: unit.id)
                    }
                }
                .padding(.horizontal, Theme.rowInset)
                .padding(.bottom, 5)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.background)
                .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.OrgUnits.above)
            }
        }
    }

    private func line(_ text: String, indent: CGFloat, proxy: ScrollViewProxy, height: CGFloat, to unit: String) -> some View {
        Button {
            // The unit lands just below the stack it will have, which is of its own ancestors, not the one being shown now.
            let own = UnitLayout.stack(of: Array(tree.pathOf(unit).dropLast()))
            let lines = own.shown.count + (own.hiddenUpTo == nil ? 0 : 1)
            let edge = lines == 0 ? 0 : CGFloat(lines) * stackLine + 5
            proxy.scrollTo("unit:\(unit)", anchor: UnitPoint(x: 0, y: height > 0 ? edge / height : 0))
        } label: {
            Text(text).font(.caption).foregroundStyle(.secondary).lineLimit(1).frame(height: stackLine, alignment: .leading).padding(.leading, indent)
                .frame(maxWidth: .infinity, alignment: .leading)
                // The whole line is the touch, not only its words: the lines stand at the stack's pitch, so they cannot be taller.
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// Finds the first row that has not scrolled out under the stack, among the rows that are drawn, and keeps its unit and depth.
    private func read(_ frames: [Int: RowFrame]) {
        let drawn = frames.sorted { $0.key < $1.key }.filter { rows.indices.contains($0.key) }
        let first = UnitLayout.firstVisible(
            count: drawn.count, bottomOf: { Double(drawn[$0].value.maxY) },
            edgeOf: { Double(stackHeight(for: rows[drawn[$0].key]) + 2) }
        )
        guard let first else { return }
        let row = rows[drawn[first].key]
        let next = Reading(unit: row.unit, isOnItsUnitsWay: row.isOnItsUnitsWay, depth: row.depth)
        if reading != next {
            reading = next
            shift = CGFloat(UnitLayout.shift(depth: row.depth, indent: Double(Self.indent)))
        }
    }
}

/// Where a row stands in the scrolled list, as far as the top of it.
struct RowFrame: Equatable {
    let minY: CGFloat
    let maxY: CGFloat
}

struct RowFramesKey: PreferenceKey {
    static let defaultValue: [Int: RowFrame] = [:]
    static func reduce(value: inout [Int: RowFrame], nextValue: () -> [Int: RowFrame]) { value.merge(nextValue()) { _, new in new } }
}
#endif
