#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The tree of units of an org, the left side of the org screen: on a phone the tree and then the unit's page pushed over it, and from 720 points the tree at the left and the
/// page beside it, the chosen unit marked in the tree by a rule at its left and a light fill (agency#1577). It draws the chart the node gave (`OrgChartStore`) and what the
/// teams' views say each member is doing; while either is read only what is not a value stays and the rest is bars, and a read that failed says so in its own region.
struct UnitsPage: View {
    /// From this width the page stands beside the tree.
    static let splitFrom: CGFloat = 720
    /// The tree's own width when the page is beside it.
    static let treeWidth: CGFloat = 340

    let store: OrgChartStore
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onSignInAgain: () -> Void

    /// What each org's tree has folded and how many children each unit has asked to see: kept by org, so that choosing another org and coming back finds them.
    @State private var folded: [String: Set<String>] = [:]
    @State private var limits: [String: [String: Int]] = [:]
    @State private var selected: String?
    @State private var tab: UnitTab?
    @State private var width: CGFloat = 0

    private var isSplit: Bool { width >= Self.splitFrom }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            banner
            if let org = store.org {
                content(of: org)
            } else if store.hasAnswered {
                UnitsEmptyView()
            } else {
                UnitsLoadingView()
            }
        }
        .background(GeometryReader { geometry in Color.clear.onAppear { width = geometry.size.width }.onChange(of: geometry.size.width) { _, now in width = now } })
        .refreshable { await store.refresh() }
        .polling { await store.refresh() }
    }

    @ViewBuilder
    private func content(of org: OrgRef) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if store.orgs.count > 1 { choice(selected: org.id) }
            switch store.chartState(of: org.id) {
            case .ready(let chart):
                if chart.units.isEmpty { UnitsEmptyView() } else { ready(chart, org: org.id) }
            case .failed(let reason):
                FailedRegion(what: Ja.OrgUnits.what, why: reason) { Task { await store.refresh() } }.padding(.horizontal, Theme.gutter)
            case .unavailable:
                UnitsEmptyView()
            case .loading, nil:
                UnitsLoadingView()
            }
        }
    }

    private func ready(_ chart: OrgChartAnswer, org: String) -> some View {
        let tree = UnitTree(units: chart.units)
        let states = store.memberStates(of: org)
        let rows = UnitLayout.rows(
            of: tree, folded: folded[org, default: []], limits: limits[org, default: [:]],
            members: { members(of: $0, in: chart, tree: tree, states: states, org: org) }
        )
        return VStack(alignment: .leading, spacing: 8) {
            Text(Ja.OrgUnits.count(units: chart.units.count, members: chart.members.count)).font(.subheadline).foregroundStyle(.secondary).padding(.horizontal, Theme.gutter)
            split(
                UnitTreeView(
                    tree: tree, rows: rows, selected: selected, isReadingStates: store.isReadingStates(of: org),
                    onSelect: { selected = $0 },
                    onToggleFold: { toggle($0, in: org) },
                    onShowMore: { more($0, in: org) },
                    onTalk: { open($0) }
                ),
                page: { unit in UnitPageView(unit: unit, head: head(of: unit, in: chart), access: { _ in .none }, requested: $tab) { _ in EmptyView() } },
                chart: chart
            )
        }
        // Another org's tree is not this one's: the chosen unit is only chosen where it is.
        .onChange(of: org) { _, _ in selected = nil }
    }

    /// The tree alone on a phone, with the page pushed over it once a unit is chosen; the tree and the page side by side from 720 points.
    @ViewBuilder
    private func split<Tree: View, Page: View>(_ tree: Tree, page: @escaping (ChartUnit?) -> Page, chart: OrgChartAnswer) -> some View {
        let unit = selected.flatMap { id in chart.units.first { $0.id == id } }
        if isSplit {
            HStack(alignment: .top, spacing: 0) {
                tree.frame(width: Self.treeWidth)
                Theme.hairline.frame(width: 1)
                if selected == nil {
                    Text(Ja.OrgUnits.Page.choose).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
                } else {
                    page(unit).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
        } else {
            tree.navigationDestination(isPresented: Binding(get: { selected != nil }, set: { if !$0 { selected = nil } })) {
                page(unit).navigationTitle(unit?.label ?? Ja.OrgUnits.Page.back)
            }
        }
    }

    /// The people and agents of a place: the org's own, or a unit's; a place the chart does not have has none to draw.
    private func members(of place: String, in chart: OrgChartAnswer, tree: UnitTree, states: MemberStates, org: String) -> [UnitMember] {
        let talkAgent: (String) -> TalkableAgent? = { member in talk?.agents.first { $0.org == org && $0.orgAgent == member } }
        if place == UnitMembers.orgPlace { return UnitMembers.members(ofOrgIn: chart, states: states, talkAgent: talkAgent) }
        guard let unit = tree.units[place] else { return [] }
        return UnitMembers.members(of: unit, in: chart, states: states, talkAgent: talkAgent)
    }

    private func head(of unit: ChartUnit?, in chart: OrgChartAnswer) -> ChartMember? {
        guard let id = unit?.head else { return nil }
        return chart.members.first { $0.id == id }
    }

    private func open(_ agent: TalkableAgent) { talk?.open(TalkTarget(agent)) }

    private func toggle(_ unit: String, in org: String) {
        var now = folded[org, default: []]
        if !now.insert(unit).inserted { now.remove(unit) }
        folded[org] = now
    }

    private func more(_ unit: String, in org: String) {
        var now = limits[org, default: [:]]
        now[unit, default: UnitLayout.page] += UnitLayout.page
        limits[org] = now
    }

    /// The choice of org, when the account has several: the tree is of one.
    private func choice(selected id: String) -> some View {
        FlowLine(spacing: 8) {
            ForEach(store.orgs, id: \.id) { one in
                Button(one.label) { store.choose(one.id) }.buttonStyle(ChoiceStyle(isSelected: one.id == id))
            }
        }
        .padding(.horizontal, Theme.gutter)
    }

    @ViewBuilder
    private var banner: some View {
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .card()
            .padding(.horizontal, Theme.gutter)
        } else if case .failed(let reason) = store.loading {
            FailedRegion(what: Ja.OrgUnits.what, why: reason) { Task { await store.refresh() } }.card().padding(.horizontal, Theme.gutter)
        }
    }
}

/// The shape of the tree while it is read: the count is the only value, so it is a bar, and the rows are bars of the real shape, a level apart.
struct UnitsLoadingView: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SkeletonLines(lines: 1).padding(.horizontal, Theme.gutter).padding(.bottom, 8)
            ForEach(Array([0, 1, 2, 1, 2].enumerated()), id: \.offset) { _, depth in
                SkeletonLines(lines: 1).padding(.leading, Theme.gutter + CGFloat(depth) * UnitTreeView.indent).frame(minHeight: 44, alignment: .leading)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(Ja.OrgUnits.loading)
    }
}

/// An org with no unit to draw.
struct UnitsEmptyView: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.OrgUnits.emptyTitle).font(.headline)
            Text(Ja.OrgUnits.emptyText).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
#endif
