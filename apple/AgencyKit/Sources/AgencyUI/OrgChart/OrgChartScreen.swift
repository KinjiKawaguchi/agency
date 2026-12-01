#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The org chart on its own: every org of the account under the account, or one org.
public struct OrgChartScreen: View {
    private let store: OrgChartStore
    private let links: ChartScreenLinks
    private let onSignInAgain: () -> Void

    /// - Parameters:
    ///   - onOpenPeople: shows the participants and their work, a link on the heading of the team the chart is focused on.
    ///   - onOpenDesk: shows the desk on the team, the same.
    ///   - onOpenResults: shows the evaluation of the team's org, the same.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        store: OrgChartStore, onOpenPeople: @escaping () -> Void, onOpenDesk: @escaping (TeamScope) -> Void, onOpenResults: @escaping (String) -> Void,
        onSignInAgain: @escaping () -> Void
    ) {
        self.store = store
        links = ChartScreenLinks(openPeople: onOpenPeople, openDesk: onOpenDesk, openResults: onOpenResults)
        self.onSignInAgain = onSignInAgain
    }

    public var body: some View {
        NavigationStack {
            OrgChartPage(store: store, screenLinks: links, onSignInAgain: onSignInAgain)
                .navigationTitle(Ja.OrgChart.title)
        }
    }
}

/// The org chart without a navigation stack around it, so that a screen with several pages can hold it.
struct OrgChartPage: View {
    let store: OrgChartStore
    /// "Talk to" on the card of an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    /// The screens linked from the heading of the team the chart is focused on.
    let screenLinks: ChartScreenLinks
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                banner
                if store.hasAnswered || !store.rows.isEmpty || !store.orgs.isEmpty {
                    OrgChartContent(
                        title: store.title, orgs: store.orgs, isAll: store.isAll, selected: store.org?.id,
                        rows: store.rows, crumbs: store.crumbs, isFocusMissing: store.isFocusMissing, isEmptyDepartment: store.isEmptyDepartment,
                        isOrgUnavailable: store.isOrgUnavailable, isOrgLoading: store.isOrgLoading,
                        chart: store.chartState, drawing: store.drawing, talk: talk, screenLinks: screenLinks,
                        chartOf: { OrgChartContent.OrgChart(state: store.chartState(of: $0), drawing: store.drawing(of: $0)) },
                        onToggleFold: { store.toggleFold($0) }, onFoldAll: { store.foldAll($0) },
                        onToggleFoldIn: { store.toggleFold($0, in: $1) }, onFoldAllIn: { store.foldAll($0, in: $1) },
                        onChoose: { store.choose($0) }, onGo: { store.go(to: $0) }, onOpenCrumb: { store.open($0) },
                        onTryAgain: { Task { await store.refresh() } }
                    )
                }
            }
            .padding(Theme.gutter)
        }
        .refreshable { await store.refresh() }
        .polling { await store.refresh() }
    }

    @ViewBuilder
    private var banner: some View {
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .card()
        } else if case .failed(let reason) = store.loading {
            FailedRegion(what: Ja.OrgChart.title, why: reason) { Task { await store.refresh() } }.card()
        } else if !store.hasAnswered && (store.loading == .loading || store.loading == .idle) && store.orgs.isEmpty {
            ForEach(0..<3, id: \.self) { _ in SkeletonCard() }
        }
    }
}

/// The choice of org and the rows of the tree. The content only.
struct OrgChartContent: View {
    let title: String
    let orgs: [OrgRef]
    let isAll: Bool
    let selected: String?
    let rows: [OrgChartRow]
    /// Where the viewer is in the chart, when it is rooted at a node.
    var crumbs: [ChartCrumb] = []
    var isFocusMissing = false
    var isEmptyDepartment = false
    var isOrgUnavailable = false
    var isOrgLoading = false
    /// What is known of the chart of people and agents of the org drawn; `nil` when every org is drawn.
    var chart: OrgChartStore.ChartState?
    var drawing: ChartDrawing?
    var talk: TalkEntry?
    /// The screens linked from the heading of the team the chart is focused on; `nil` offers none.
    var screenLinks: ChartScreenLinks?
    /// The chart of an org written in units, for the chart of every org, which draws each org in its own shape; `nil` offers none.
    var chartOf: ((String) -> OrgChart)?
    var onToggleFold: ((String) -> Void)?
    var onFoldAll: ((Bool) -> Void)?
    /// The same for the chart of one org among all: the unit and the org, the choice and the org.
    var onToggleFoldIn: ((String, String) -> Void)?
    var onFoldAllIn: ((Bool, String) -> Void)?
    var onChoose: ((String) -> Void)?
    /// Roots the chart at a node: an org, a department or unit, or a team.
    var onGo: ((ChartTarget) -> Void)?
    var onOpenCrumb: ((ChartCrumb) -> Void)?
    var onTryAgain: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.title3.weight(.semibold)).wrapping()
            if orgs.isEmpty {
                Text(Ja.OrgChart.noOrgs).font(.subheadline).foregroundStyle(.secondary).wrapping()
            } else {
                choice
                if !crumbs.isEmpty { ChartCrumbsView(crumbs: crumbs, onOpen: onOpenCrumb) }
                if isOrgUnavailable {
                    FailedRegion(what: Ja.OrgChart.title, why: Ja.OrgChart.orgUnavailable, onTryAgain: onTryAgain)
                } else if isOrgLoading {
                    ForEach(0..<3, id: \.self) { _ in SkeletonCard() }
                }
                if isFocusMissing {
                    ChartNoSuchFocusView { selected.map { onGo?(ChartTarget(org: $0)) } }
                } else {
                    peopleChart
                    ForEach(rows) { row in
                        if case .chart(let org) = row.content {
                            orgChart(of: org).padding(.leading, CGFloat(row.depth) * 14)
                        } else {
                            OrgChartRowView(row: row, screenLinks: screenLinks, org: selected, onGo: onGo)
                        }
                    }
                    if isEmptyDepartment { Text(Ja.OrgChart.emptyDepartment).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                }
            }
        }
    }

    /// What the chart of an org in units is: its state and, once read, its drawing.
    struct OrgChart {
        let state: OrgChartStore.ChartState?
        let drawing: ChartDrawing?
    }

    /// The chart of people and agents: loading until the node answers, and its failure when it fails; a node without it is drawn from the rows.
    @ViewBuilder
    private var peopleChart: some View {
        chartView(OrgChart(state: chart, drawing: drawing), org: selected, onToggleFold: onToggleFold, onFoldAll: onFoldAll)
    }

    /// The chart of one org in the chart of every org: the same views, with the folds of that org.
    @ViewBuilder
    private func orgChart(of org: String) -> some View {
        let one = chartOf?(org) ?? OrgChart(state: nil, drawing: nil)
        chartView(
            one.state == nil ? OrgChart(state: .loading, drawing: nil) : one, org: org,
            onToggleFold: onToggleFoldIn.map { toggle in { toggle($0, org) } }, onFoldAll: onFoldAllIn.map { fold in { fold($0, org) } }
        )
    }

    @ViewBuilder
    private func chartView(_ one: OrgChart, org: String?, onToggleFold: ((String) -> Void)?, onFoldAll: ((Bool) -> Void)?) -> some View {
        switch one.state {
        case .loading: ForEach(0..<3, id: \.self) { _ in SkeletonCard() }
        case .failed(let reason): FailedRegion(what: Ja.OrgChart.title, why: reason, onTryAgain: onTryAgain)
        case .ready:
            if let drawing = one.drawing {
                PeopleChartView(
                    drawing: drawing, talking: talk.flatMap { entry in org.map { ChartTalking(entry: entry, org: $0) } }, screenLinks: screenLinks,
                    org: org, onToggleFold: onToggleFold, onFoldAll: onFoldAll,
                    onFocus: onGo.flatMap { go in org.map { org in { go(ChartTarget(org: org, focus: .unit($0))) } } }
                )
            }
        case .unavailable, nil: EmptyView()
        }
    }

    /// The organization menu, with "all" first when there is more than one.
    @ViewBuilder
    private var choice: some View {
        if orgs.count > 1 {
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.OrgChart.org).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                FlowLine(spacing: 8) {
                    Button(Ja.OrgChart.allOrgs) { onChoose?(OrgChartStore.all) }.buttonStyle(ChoiceStyle(isSelected: isAll))
                    ForEach(orgs, id: \.id) { one in
                        Button(one.label) { onChoose?(one.id) }.buttonStyle(ChoiceStyle(isSelected: !isAll && one.id == selected))
                    }
                }
            }
        }
    }
}
#endif
