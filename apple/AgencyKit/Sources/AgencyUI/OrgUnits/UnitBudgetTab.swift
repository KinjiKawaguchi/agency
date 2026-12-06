#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 予算 tab of a unit's page (`web/src/units/tabs/budget`, `UnitWeekly`): this week's spend against the unit's weekly budget, as the node worked it out. The amounts are business data: they are
/// kept in memory only, and a plain cover goes over them whenever the iPhone app is not in front.
struct UnitBudgetTab: View {
    let store: UnitBudgetsStore
    let org: String
    let unit: String
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.UnitBudget.weekly).font(.headline)
                switch store.body(of: unit, in: org) {
                case .loading: UnitBudgetLoading()
                case .weekly(let weekly): UnitWeeklyView(weekly: weekly)
                case .failed(let reason): FailedRegion(what: Ja.UnitBudget.weekly, why: reason) { Task { await store.refresh(org: org) } }
                case .signInEnded: signInEnded
                }
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling { await store.refresh(org: org) }
        .coveredWhenInactive()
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
    var body: some View {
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
            end: weekly.spent > Double(weekly.cap ?? 0) ? Ja.UnitBudget.spentTotal(spent) : Ja.UnitBudget.capPercent(cap),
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
