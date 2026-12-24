#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The tree of units of an org, the left side of the org screen: on a phone the tree and then the unit's page pushed over it, and from 720 points the tree at the left and the
/// page beside it, the chosen unit marked in the tree by a rule at its left and a light fill (agency#1577). It draws the chart the node gave (`OrgChartStore`) and what the
/// teams' views say each member is doing; while either is read only what is not a value stays and the rest is bars, and a read that failed says so in its own region.
struct UnitsPage: View {
    /// From this width the page stands beside the tree.
    static let splitFrom: CGFloat = Theme.splitFrom
    /// The tree's own width when the page is beside it.
    static let treeWidth: CGFloat = 340

    let store: OrgChartStore
    /// What the tabs of a unit's page draw, and what says whether a tab is offered: the owner's tickets, numbers and budgets.
    let unitPage: UnitPageKit
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onSignInAgain: () -> Void
    /// Opens a request of the viewer in the inbox, by its desk key: the link on the page of a member who waits for their answer.
    var onOpenRequest: (String) -> Void = { _ in }
    /// Opens the inbox on every team: the link on the owner's own page, of the requests that wait for their answer.
    var onOpenInbox: () -> Void = {}
    /// The unit a link names (the router's), until this page has taken it.
    private let toOpen: Binding<UnitRoute?>

    /// What each org's tree has folded and how many children each unit has asked to see: kept by org, so that choosing another org and coming back finds them.
    @State private var folded: [String: Set<String>] = [:]
    @State private var limits: [String: [String: Int]] = [:]
    @State private var selected: String?
    /// The unit whose page was just left by going back: the tree keeps it marked and in view.
    @State private var lastLeft: String?
    @State private var tab: UnitTab?
    /// The member whose page is open, with the place of the tree it was opened from, which its way back goes to.
    @State private var opened: OpenedMember?
    /// The task, or the narrowing of a team's tasks, that a member's page was left for: the unit page of the team opens on it, and its way back leads to the member's page.
    @State private var heldStart: HeldStart?
    /// The org this page draws, once the viewer has chosen one here: the org chart page's own choice is not moved by it, so the two pages do not take each other's org.
    @State private var orgID: String?
    /// The unit the last link named: another org's tree is not this one's, except for the org the link chose.
    @State private var requested: UnitRoute?

    /// - Parameters:
    ///   - selected: the unit open when the page first draws, as an address or the last open unit would name it; `nil` opens none.
    ///   - tab: the tab of its page asked for, as an address would name it; `nil` opens the first the viewer has.
    ///   - toOpen: the unit a link names, which this page chooses (with its org) and then lets go of; `nil` names none.
    init(
        store: OrgChartStore, unitPage: UnitPageKit, talk: TalkEntry? = nil, selected: String? = nil, tab: UnitTab? = nil, toOpen: Binding<UnitRoute?> = .constant(nil),
        onOpenRequest: @escaping (String) -> Void = { _ in }, onOpenInbox: @escaping () -> Void = {}, onSignInAgain: @escaping () -> Void
    ) {
        self.onOpenRequest = onOpenRequest
        self.onOpenInbox = onOpenInbox
        self.store = store
        self.unitPage = unitPage
        self.talk = talk
        self.toOpen = toOpen
        self.onSignInAgain = onSignInAgain
        _selected = State(initialValue: selected)
        _tab = State(initialValue: tab)
    }

    private var tickets: TicketsStore { unitPage.tickets }
    private var outcomes: OutcomesStore? { unitPage.outcomes }
    private var budgets: UnitBudgetKit? { unitPage.budgets }
    private var plugins: UnitPluginsStore? { unitPage.plugins }
    private var activity: ActivityStreamStore? { unitPage.activity }

    /// What the tasks tab of a team opens on when it is entered from a member's page.
    private struct HeldStart: Equatable {
        let team: String
        let task: UnitTask?
        let filters: TaskFilters
    }

    /// A member's page that is open: who, and the place (a unit's id, or `UnitMembers.orgPlace`) of the row it was opened from.
    private struct OpenedMember: Equatable {
        let id: String
        let place: String
    }

    /// Whether the width is one the page stands beside the tree in; the width is the geometry of this layout pass, so that the first drawing has it.
    private func isSplit(_ geometry: GeometryProxy) -> Bool { geometry.size.width >= Self.splitFrom }

    var body: some View {
        GeometryReader { geometry in
            VStack(alignment: .leading, spacing: 0) {
                banner
                if let org = store.orgs.first(where: { $0.id == orgID }) ?? store.org {
                    content(of: org, isSplit: isSplit(geometry))
                } else if store.orgsRead.whole != nil {
                    UnitsEmptyView()
                } else {
                    UnitsLoadingView()
                }
            }
        }
        .refreshable {
            await store.refresh()
            await tickets.refresh()
            await outcomes?.refresh()
        }
        .polling { await store.refresh() }
        .onChange(of: toOpen.wrappedValue, initial: true) { _, _ in takeLink() }
        // A link that arrived before the node said which orgs the account has waits for it.
        .onChange(of: store.orgs.map(\.id)) { _, _ in takeLink() }
    }

    /// The unit a link names: its org is the one this page draws, its tree is read when it was not yet, and the unit is the one chosen. Taken only once the node has said the org is
    /// the account's; an org that is not is never chosen, and the viewer's own choice of a page ends the wait.
    private func takeLink() {
        guard let link = toOpen.wrappedValue, store.orgs.contains(where: { $0.id == link.org }) else { return }
        requested = link
        orgID = link.org
        opened = nil
        selected = link.unit
        tab = nil
        store.askForChartIfNeeded(of: link.org)
        toOpen.wrappedValue = nil
    }

    @ViewBuilder
    private func content(of org: OrgRef, isSplit: Bool) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if store.orgs.count > 1 { choice(selected: org.id) }
            switch store.chartState(of: org.id) {
            case .ready(let chart):
                if chart.units.isEmpty { UnitsEmptyView() } else { ready(chart, org: org.id, isSplit: isSplit) }
            case .failed(let reason):
                FailedRegion(what: Ja.OrgUnits.what, why: reason) { Task { await store.refresh() } }.padding(.horizontal, Theme.gutter)
            case .unavailable:
                OldNodeView()
            case .loading, nil:
                UnitsLoadingView()
            }
        }
    }

    private func ready(_ chart: OrgChartAnswer, org: String, isSplit: Bool) -> some View {
        let tree = UnitTree(units: chart.units)
        // The members of every place are grouped once for the chart, not found again for each row.
        let states = store.memberStates(of: org)
        let grouped = UnitMembers.all(in: chart, states: states, talkAgent: { member in talk?.agents.first { $0.org == org && $0.orgAgent == member } })
        let seats = UnitSeats.all(in: chart)
        let rows = UnitLayout.rows(
            of: tree, folded: folded[org, default: []], limits: limits[org, default: [:]], members: { grouped[$0, default: []] }, seats: { seats[$0, default: []] }
        )
        // A unit that left the chart in a later read is no longer chosen: no page is kept open for it.
        let chosen = selected.flatMap { tree.units[$0] }
        return VStack(alignment: .leading, spacing: 8) {
            counts(of: chart)
            split(
                UnitSearchPanel(chart: chart, tree: tree, onOpen: { open($0, org: org, tree: tree) }) {
                    UnitTreeView(
                        tree: tree, rows: rows, selected: UnitsStack.marked(chosen: chosen?.id, lastLeft: lastLeft, isSplit: isSplit), reveal: lastLeft, isReadingStates: store.isReadingStates(of: org), isMarked: { plugins?.isMarked($0, in: org) == true },
                        footer: unitPage.convergence.map { AnyView(ConvergenceSection(store: $0, org: org)) },
                        onSelect: { choose($0) },
                        onToggleFold: { toggle($0, in: org) },
                        onShowMore: { more($0, in: org) },
                        onOpenMember: { heldStart = nil; opened = OpenedMember(id: $0.member.id, place: $0.place) },
                        onTalk: { open($0) }
                    )
                },
                member: stack(isSplit: isSplit).showsMember ? opened.map { opened in memberPage(opened, chart: chart, tree: tree, grouped: grouped, org: org, isSplit: isSplit) } : nil,
                page: { unit in
                    UnitPageView(unit: unit, head: head(of: unit, in: chart), access: { access(of: $0, org: org, unit: unit?.id) }, requested: $tab, crumbs: crumbs(of: unit, in: tree), onOpenUnit: { choose($0) }, onOpenHead: { openHead($0, of: unit) }, actions: { one in
                        NewTaskHeadAction(tickets: tickets, org: org, unit: one.id, tree: tree)
                    }) { tab in
                        frame(of: tab, unit: unit, chart: chart, tree: tree, org: org)
                    }
                    // Whether the 予算 tab is offered for a unit is known only after the node has answered for the teams under it.
                    .task(id: unit?.id) {
                        guard let unit else { return }
                        await budgets?.spend.refresh(org: org, unit: unit.id, teams: UnitTasksScope.teams(of: unit.id, in: tree))
                    }
                },
                chart: chart, chosen: chosen, isSplit: isSplit
            )
        }
        // Whether the 予算 tab is offered is known only after the node has answered for this org.
        .task(id: org) { await budgets?.budgets.refresh(org: org) }
        // The units the tree marks with "!" are the node's word, read again while the tree is shown.
        .task(id: org) {
            while !Task.isCancelled {
                await plugins?.refresh(org: org)
                try? await Task.sleep(for: .seconds(Ja.Loading.pollSeconds))
            }
        }
        // The versions the org's nodes hold are the node's word, read again while the tree is shown.
        .task(id: org) {
            while !Task.isCancelled {
                await unitPage.convergence?.refresh(org: org)
                try? await Task.sleep(for: .seconds(Ja.Loading.pollSeconds))
            }
        }
        // Another org's tree is not this one's: the chosen unit is only chosen where it is.
        .onChange(of: org) { _, now in
            lastLeft = nil
            opened = nil
            heldStart = nil
            if requested?.org != now { selected = nil }
        }
        .onChange(of: chosen == nil) { _, isGone in if isGone { selected = nil } }
    }

    /// How many units and members the org has, and how many seats no one has taken.
    private func counts(of chart: OrgChartAnswer) -> some View {
        HStack(spacing: 10) {
            Text(Ja.OrgUnits.count(units: chart.units.count, members: chart.members.count))
            if let seats = UnitSeats.count(in: chart) { SeatCount(count: seats) }
        }
        .font(.subheadline).foregroundStyle(.secondary).padding(.horizontal, Theme.gutter)
    }

    /// The tree alone on a phone, with the page pushed over it once a unit is chosen; the tree and the page side by side from 720 points.
    @ViewBuilder
    private func split<Tree: View, Page: View, Member: View>(
        _ tree: Tree, member: Member?, page: @escaping (ChartUnit?) -> Page, chart: OrgChartAnswer, chosen unit: ChartUnit?, isSplit: Bool
    ) -> some View {
        if isSplit {
            HStack(alignment: .top, spacing: 0) {
                tree.frame(width: Self.treeWidth)
                Theme.hairline.frame(width: 1)
                if let member {
                    member.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                } else if unit == nil {
                    Text(Ja.OrgUnits.Page.choose).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
                } else {
                    page(unit).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
        } else {
            // One stack: the tree, then a member, then the unit (or the task) opened from them. Back pops one step, and a unit opened from a member is pushed over the member's page.
            let unitScreen = page(unit).navigationTitle(unit?.label ?? Ja.OrgUnits.Page.back)
                // A task and a project of its タスク tab are screens pushed over it.
                .environment(\.isUnitPageStacked, true)
            let stack = self.stack(isSplit: false)
            tree.navigationDestination(isPresented: Binding(get: { stack.pushesMember }, set: { if !$0 { opened = nil } })) {
                if let member {
                    member.navigationDestination(isPresented: Binding(get: { stack.pushesUnitOverMember }, set: { closeUnit($0) })) { unitScreen }
                }
            }
            .navigationDestination(isPresented: Binding(get: { stack.pushesUnitOverTree }, set: { closeUnit($0) })) { unitScreen }
        }
    }

    /// What each tab needs. The 状態 tab reads the teams' views the org screen has already read; the タスク tab needs the owner's read of the org's tickets; the 目標 tab is every reader's, since the targets are in
    /// the chart (its numbers are the owner's and come with the 成果 read); each other tab says what it needs when its own slice comes (agency#1578), and until then it is not offered.
    private func access(of tab: UnitTab, org: String, unit: String?) -> TabAccess {
        switch tab {
        case .state: .available
        case .tasks: tickets.access(of: org)
        case .results: outcomes?.resultsAccess(of: org) ?? .none
        case .budget: unit.flatMap { unit in budgets?.access(org: org, unit: unit) } ?? .none
        case .goal: .available
        }
    }

    @ViewBuilder
    private func frame(of tab: UnitTab, unit: ChartUnit?, chart: OrgChartAnswer, tree: UnitTree, org: String) -> some View {
        switch tab {
        case .state:
            if let unit {
                let teams = UnitSubtree.teamsUnder(unit.id, org: org, in: tree)
                UnitStateTab(
                    participants: UnitParticipants.make(teams: teams) { store.teamRead(org: $0.org, team: $0.team) }, plugins: pluginsScope(org: org, unit: unit.id, tree: tree),
                    custody: custodyScope(org: org, unit: unit), talk: talk, onTryAgain: { Task { await store.refresh() } }
                )
            }
        case .tasks:
            if let unit { UnitTasksTab(org: org, chart: chart, tree: tree, unit: unit.id, tickets: tickets, onSignInAgain: onSignInAgain, start: taskStart(for: unit.id, chart: chart)) }
        case .results:
            if let outcomes { UnitResultsTab(store: outcomes, org: org, onSignInAgain: onSignInAgain) }
        case .budget:
            if let unit, let budgets {
                UnitBudgetTab(
                    budgets: budgets.budgets, spend: budgets.spend, funding: budgets.funding, change: budgets.change, org: org, unit: unit.id, tree: tree,
                    onOpenUnit: { opened = nil; selected = $0; self.tab = .budget }, onSignInAgain: onSignInAgain
                )
            }
        case .goal:
            if let unit { UnitGoalTab(chart: chart, unit: unit.id, course: outcomes?.goalCourse(of: org) ?? .none, store: outcomes, org: org, plugins: pluginsScope(org: org, unit: unit.id, tree: tree)) }
        }
    }

    /// The plugins of a unit, with the names of the org's units for where one is attached.
    private func pluginsScope(org: String, unit: String, tree: UnitTree) -> PluginsScope? {
        plugins.map { store in PluginsScope(store: store, org: org, unit: unit, label: { tree.units[$0]?.label ?? $0 }) }
    }

    /// Who may write to the unit's team: only for a unit that is a team, in an org whose root key this node holds. A team's id is its unit's.
    private func custodyScope(org: String, unit: ChartUnit) -> TalkCustodyScope? {
        guard let custody = unitPage.talkCustody, let team = unit.team, store.orgs.contains(where: { $0.id == org && $0.isRoot }) else { return nil }
        return TalkCustodyScope(store: custody, org: org, team: unit.id, custody: team.talkCustody) { Task { await store.refresh() } }
    }

    /// A unit of the tree was chosen: nothing opened from a member's page stays open beside it.
    private func choose(_ unit: String) {
        opened = nil
        heldStart = nil
        selected = unit
    }

    /// A unit opened from a member's page on a phone is pushed over it, so that going back uncovers the member's page; beside the tree there is no stack, and it takes the member's place.
    private func openUnit(_ unit: String, isSplit: Bool) {
        if isSplit { choose(unit); return }
        heldStart = nil
        selected = unit
    }

    /// What is drawn of the tree, the member's page and the unit's page, and how.
    private func stack(isSplit: Bool) -> UnitsStack {
        UnitsStack(isSplit: isSplit, hasMember: opened != nil, hasUnit: selected != nil, isLeftForTasks: heldStart != nil)
    }

    /// Where the tab of a unit is entered from the page of a member: only the team's own unit, and the way back is named for the member.
    private func taskStart(for unit: String, chart: OrgChartAnswer) -> TaskStart? {
        guard let from = heldStart, from.team == unit, let id = opened?.id, let member = chart.members.first(where: { $0.id == id }) else { return nil }
        return TaskStart(task: from.task, filters: from.filters, backName: member.label, onLeave: leaveTasks)
    }

    /// The way back from a task opened from a member's page: the unit page closes and the member's page is there again.
    private func leaveTasks() {
        heldStart = nil
        selected = nil
        tab = nil
    }

    /// Opens a task of a member, or the tab narrowed to the name their team gives them, in the unit of its team: the tree has one for every team the account lists.
    private func openHeld(team: String, task: UnitTask?, filters: TaskFilters, tree: UnitTree) {
        guard tree.units[team] != nil else { return }
        heldStart = HeldStart(team: team, task: task, filters: filters)
        selected = team
        tab = .tasks
    }

    /// The page of the member that is open: what the teams' views say of them, the unit it was opened from, and the ways out (back, the conversation, the request that waits).
    private func memberPage(_ open: OpenedMember, chart: OrgChartAnswer, tree: UnitTree, grouped: [String: [UnitMember]], org: String, isSplit: Bool) -> some View {
        let member = chart.members.first { $0.id == open.id }
        let page = member.map { MemberPage.of($0, in: chart, snapshots: store.snapshots(of: org), isReadingStates: store.isReadingStates(of: org)) }
        let from = tree.units[open.place]
        let read = tickets.orgs.first { $0.id == org }
        let held = page.map { shown in
            HeldSection.of(
                shown, chart: chart, names: MemberNames.of(shown, reads: store.teamReads(of: org)), access: tickets.access(of: org),
                answer: read?.answer, failure: read?.failure ?? tickets.failureReason
            )
        } ?? .hidden
        let streamTeams = MemberRecent.teams(of: page, org: org, tree: tree)
        let recent = MemberRecent.section(
            of: page, org: org, tree: tree, activity: activity, access: tickets.access(of: org), answer: read?.answer, hasFailed: (read?.failure ?? tickets.failureReason) != nil, now: Date()
        )
        return MemberPageView(
            page: page, backUnit: from, talk: member.flatMap { found in talk?.agents.first { $0.org == org && $0.orgAgent == found.id } },
            onBack: {
                opened = nil
                if let from { selected = from.id }
            },
            onTalk: { self.open($0) }, now: page.map { MemberNow.of($0, in: chart, reads: store.teamReads(of: org)) },
            onOpenRequest: onOpenRequest, onOpenInbox: onOpenInbox,
            held: held, teamLabel: { id in chart.units.first { $0.id == id }?.label ?? id },
            onOpenTask: { openHeld(team: $0.team, task: $0, filters: .none, tree: tree) },
            onOpenBacklog: { openHeld(team: $0.team, task: nil, filters: TaskFilters(assignee: .only($0.name)), tree: tree) },
            onRetryHeld: { Task { await tickets.refresh() } },
            permissions: member.map { MemberPermissions.of($0, isViewer: chart.viewer == $0.id, isRootNode: store.orgs.first { $0.id == org }?.isRoot == true) },
            places: member.map { MemberPlaces.of($0, in: chart) }, onOpenUnit: { openUnit($0, isSplit: isSplit) }, recent: recent
        )
        .navigationTitle(member?.label ?? Ja.OrgUnits.Page.back)
        // The tasks they hold are the owner's tickets, which are asked again as the tasks tab asks them, for as long as the page says they could not be read.
        .polling { if held != .hidden { await tickets.refresh() } }
        // What moved under their name is asked of the teams the page reads, as often as the rest of the page.
        .polling { await activity?.refresh(teams: streamTeams.map { StreamTeam(org: $0.org, team: $0.team) }) }
    }

    private func head(of unit: ChartUnit?, in chart: OrgChartAnswer) -> ChartMember? {
        guard let id = unit?.head else { return nil }
        return chart.members.first { $0.id == id }
    }

    /// A match of the search is made a row of the tree, and then opened: a unit is chosen, a member's page is opened from the place whose rows they are in.
    private func open(_ hit: UnitSearchHit, org: String, tree: UnitTree) {
        let shown = UnitSearch.revealing(hit, in: tree, folded: folded[org, default: []], limits: limits[org, default: [:]])
        folded[org] = shown.folded
        limits[org] = shown.limits
        switch hit.target {
        case .unit(let id):
            choose(id)
        case .member(let id, let place):
            heldStart = nil
            opened = OpenedMember(id: id, place: place)
        }
    }

    /// The crumbs over a unit's page; none for a unit the chart does not have.
    private func crumbs(of unit: ChartUnit?, in tree: UnitTree) -> UnitCrumbs {
        guard let unit else { return UnitCrumbs(path: []) }
        return UnitCrumbs(path: tree.pathOf(unit.id))
    }

    /// The unit's head, whose page opens as it does from a row of the tree, and whose way back leads to this unit.
    private func openHead(_ head: ChartMember, of unit: ChartUnit?) {
        guard let unit else { return }
        heldStart = nil
        opened = OpenedMember(id: head.id, place: unit.id)
    }

    private func open(_ agent: TalkableAgent) { talk?.open(TalkTarget(agent)) }

    /// A unit's page that was popped: the unit just left is kept for the tree, and the task it was opened for is forgotten. A method, and called from the setter of each
    /// binding, because a closure kept in a variable is not `@Sendable` and the iOS 27 SDK warns of converting it.
    private func closeUnit(_ isOpen: Bool) {
        if !isOpen { lastLeft = selected ?? lastLeft; selected = nil; heldStart = nil }
    }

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
                Button(one.label) {
                    // The same unit id in another org is another unit: nothing stays chosen across orgs.
                    if one.id != id { selected = nil }
                    orgID = one.id
                    store.askForChartIfNeeded(of: one.id)
                }
                .buttonStyle(ChoiceStyle(isSelected: one.id == id))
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
        } else if let reason = store.failureReason {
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

/// What a node that does not give the chart of units says in place of the tree: it cannot give the org screen.
struct OldNodeView: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.OrgUnits.oldNodeTitle).font(.headline)
            Text(Ja.OrgUnits.oldNodeText).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
#endif
