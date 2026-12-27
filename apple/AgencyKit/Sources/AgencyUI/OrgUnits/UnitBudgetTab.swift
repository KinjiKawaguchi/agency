#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 予算 tab of a unit's page (`web/src/pages/org-chart/ui/tabs/budget`): this week's spend against the unit's weekly budget as the node worked it out (`UnitWeekly`), and where the spend went among the
/// units below (`UnitSpend`). A node that does not give the units' budgets still gives the teams' spend, which is the first region then. The amounts are business data: they are kept in memory
/// only, and a plain cover goes over them whenever the iPhone app is not in front.
struct UnitBudgetTab: View {
    let budgets: UnitBudgetsStore
    let spend: TeamSpendStore
    let funding: OrgFundingStore
    let change: UnitBudgetChangeStore
    let org: String
    let unit: String
    let tree: UnitTree
    let onOpenUnit: (String) -> Void
    let onSignInAgain: () -> Void

    private var teams: [String] { UnitTasksScope.teams(of: unit, in: tree) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                weekly
                allocation
                breakdown
                subscriptions
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling {
            await budgets.refresh(org: org)
            await change.refresh(org: org)
            await spend.refresh(org: org, unit: unit, teams: teams)
            await funding.refresh(org: org)
        }
        .coveredWhenInactive()
    }

    @ViewBuilder
    private var weekly: some View {
        if budgets.access(of: org) != .none {
            region(Ja.UnitBudget.weekly) {
                switch budgets.body(of: unit, in: org) {
                case .loading: UnitBudgetLoading()
                case .weekly(let weekly):
                    UnitWeeklyView(weekly: weekly)
                    UnitBudgetChangeControls(change: change, budgets: budgets, org: org, unit: unit, tree: tree)
                case .failed(let reason): FailedRegion(what: Ja.UnitBudget.weekly, why: reason) { Task { await budgets.refresh(org: org) } }
                case .signInEnded: signInEnded
                }
            }
        } else {
            switch spend.read(org: org, unit: unit) {
            case .loading: region(Ja.UnitBudget.weekly) { UnitBudgetLoading() }
            case .none: EmptyView()
            case .failed(let reason): region(Ja.UnitBudget.weekly) { FailedRegion(what: Ja.UnitBudget.weekly, why: reason) { Task { await refreshSpend() } } }
            case .ready(let readings):
                region(Ja.UnitBudget.weekly) { UnitSpendTotalView(spend: UnitSpend.of(readings), labels: labels, onTryAgain: { Task { await refreshSpend() } }) }
            }
        }
    }

    @ViewBuilder
    private var allocation: some View {
        if !tree.childrenOf(unit).isEmpty, budgets.access(of: org) != .none {
            region(Ja.UnitBudget.allocation) {
                switch budgets.allocation(of: unit, in: tree, org: org) {
                case .loading: UnitBudgetLoading()
                case .allocation(let allocation): UnitAllocationView(allocation: allocation, onOpen: onOpenUnit)
                case .failed(let reason): FailedRegion(what: Ja.UnitBudget.allocation, why: reason) { Task { await budgets.refresh(org: org) } }
                case .signInEnded: signInEnded
                }
            }
        }
    }

    @ViewBuilder
    private var breakdown: some View {
        if !tree.childrenOf(unit).isEmpty {
            switch spend.read(org: org, unit: unit) {
            case .loading: region(Ja.UnitBudget.breakdown) { UnitBudgetLoading() }
            case .none: EmptyView()
            case .failed(let reason): region(Ja.UnitBudget.breakdown) { FailedRegion(what: Ja.UnitBudget.breakdown, why: reason) { Task { await refreshSpend() } } }
            case .ready(let readings):
                let total = UnitSpend.of(readings)
                let rows = UnitSpend.breakdown(of: unit, in: tree, readings: readings)
                if total.differentWeeks == nil, !rows.isEmpty {
                    region(Ja.UnitBudget.breakdown) { UnitBreakdownView(rows: rows, total: total, labels: labels, onOpen: onOpenUnit) }
                }
            }
        }
    }

    /// The subscriptions of the nodes the unit's teams run on.
    @ViewBuilder
    private var subscriptions: some View {
        if UnitSubscriptionsAccess.isShown(funding: funding.access(of: org), spend: spend.read(org: org, unit: unit)) {
            region(Ja.UnitBudget.subscriptions) {
                switch funding.read(org: org) {
                case .loading: UnitBudgetLoading(isQuiet: true)
                case .none: EmptyView()
                case .failed(let reason): FailedRegion(what: Ja.UnitBudget.subscriptions, why: reason) { Task { await funding.refresh(org: org) } }
                case .ready(let answer):
                    let nodes = UnitSubscriptions.nodes(of: unit, in: tree, funding: answer, now: Date())
                    if nodes.isEmpty {
                        Text(Ja.UnitBudget.unavailable).font(.subheadline).foregroundStyle(.secondary).wrapping()
                    } else {
                        UnitSubscriptionsView(nodes: nodes, now: Date(), onTryAgain: { Task { await funding.refresh(org: org) } })
                    }
                }
            }
        }
    }

    private var labels: [String: String] { tree.units.mapValues(\.label) }

    private func refreshSpend() async { await spend.refresh(org: org, unit: unit, teams: teams) }

    private func region<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.headline)
            content()
        }
    }

    private var signInEnded: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
            Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
        }
    }
}

/// While the first read is awaited: the heading above is real, the amounts are bars.
private struct UnitBudgetLoading: View {
    /// A region that has no amount: two bars and no figure.
    var isQuiet = false

    var body: some View {
        if isQuiet {
            VStack(alignment: .leading, spacing: 8) {
                Color.secondary.opacity(0.2).frame(height: 16)
                Color.secondary.opacity(0.2).frame(width: 160, height: 16)
            }
            .redacted(reason: .placeholder)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Ja.Loading.loading)
        } else {
            amounts
        }
    }

    private var amounts: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("00月00日 から").font(.caption)
            Text("$00,000").font(.title.weight(.bold))
            Color.secondary.opacity(0.2).frame(height: 44)
        }
        .redacted(reason: .placeholder)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Loading.loading)
    }
}

/// The weekly region: since when, the spend and the budget, the bar with the budget's 100% mark, and what is left or how far past it the spend is.
struct UnitWeeklyView: View {
    let weekly: UnitWeekly

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.UnitBudget.since(JaFormat.shortDate(weekly.weekStart))).font(.caption).foregroundStyle(.secondary)
            if weekly.cap == nil { Text(Ja.UnitBudget.noBudget).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            if weekly.isPartial { Text(Ja.UnitBudget.partial).font(.subheadline).wrapping() }
            amounts
            if let cap = weekly.cap { budgeted(cap: UnitWeekly.money(Double(cap))) }
        }
        .accessibilityElement(children: .contain)
    }

    private var amounts: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(UnitWeekly.money(weekly.spent)).font(.title.weight(.bold)).monospacedDigit()
            if let cap = weekly.cap { Text(Ja.UnitBudget.cap(UnitWeekly.money(Double(cap)))).font(.subheadline).foregroundStyle(.secondary) }
        }
    }

    @ViewBuilder
    private func budgeted(cap: String) -> some View {
        let spent = UnitWeekly.money(weekly.spent)
        GaugeBar(
            fraction: weekly.spentFraction, fill: weekly.isOver ? Theme.danger : .accentColor,
            // The mark is named above the bar only when it stands inside it: at the end the words under the bar say the same.
            marks: [GaugeBar.Mark(fraction: weekly.capFraction, name: weekly.capFraction < 1 ? Ja.UnitBudget.capPercent(cap) : "", color: weekly.isOver ? Theme.danger : .primary)],
            end: weekly.isSpentPastBudget ? Ja.UnitBudget.spentTotal(spent) : Ja.UnitBudget.capPercent(cap),
            spoken: Ja.UnitBudget.spentAgainst(cap, spent)
        )
        if let excess = weekly.excess {
            Text(Ja.UnitBudget.beyond(UnitWeekly.money(excess))).font(.subheadline).wrapping()
        } else if let remaining = weekly.remaining {
            Text(Ja.UnitBudget.remaining(UnitWeekly.money(remaining))).font(.subheadline).wrapping()
        }
        if weekly.isOver {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.UnitBudget.overSpend).font(.subheadline.weight(.semibold))
                Text(Ja.UnitBudget.overSpendDetail(cap, spent)).font(.subheadline).wrapping()
            }
            .notice(Theme.danger)
        }
    }
}
#endif
