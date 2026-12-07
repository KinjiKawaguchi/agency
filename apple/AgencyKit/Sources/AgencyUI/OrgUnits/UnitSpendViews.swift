#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The weekly region of a node that gives no budget of the units: only the spend of the teams, with no budget to set it against (`web` `BudgetRead`).
struct UnitSpendTotalView: View {
    let spend: UnitSpend
    /// The label of each unit, to name the teams that were not read.
    let labels: [String: String]
    let onTryAgain: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let week = spend.weekStart { Text(Ja.UnitBudget.since(JaFormat.shortDate(week))).font(.caption).foregroundStyle(.secondary) }
            Text(Ja.UnitBudget.noBudget).font(.subheadline).foregroundStyle(.secondary).wrapping()
            if let amount = spend.amount {
                Text(UnitWeekly.money(amount)).font(.title.weight(.bold)).monospacedDigit()
            } else if spend.differentWeeks == nil {
                Text(Ja.UnitBudget.noSpend).font(.subheadline).wrapping()
            }
            if let weeks = spend.differentWeeks {
                Text(Ja.UnitBudget.differentWeeks(names(weeks))).font(.subheadline).wrapping().notice(Theme.warning)
            }
            if !spend.unread.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(Ja.UnitBudget.unread(names(spend.unread))).font(.subheadline).wrapping()
                    if spend.amount != nil { Text(Ja.UnitBudget.partial).font(.subheadline).wrapping() }
                    Button(Ja.Loading.tryAgain, action: onTryAgain).buttonStyle(.bordered).font(.subheadline)
                }
                .notice(Theme.warning)
            }
        }
    }

    private func names(_ units: [String]) -> String { Ja.UnitBudget.names(units.map { labels[$0] ?? $0 }) }
}

/// Where the spend went: one line for the unit itself and each unit directly below it, with a bar of its share of the total and the percent it is of it.
struct UnitBreakdownView: View {
    let rows: [UnitSpend.Row]
    let total: UnitSpend
    let labels: [String: String]
    let onOpen: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(Ja.UnitBudget.breakdownHint).font(.caption).foregroundStyle(.secondary).wrapping()
            ForEach(rows) { row in line(row) }
        }
    }

    @ViewBuilder
    private func line(_ row: UnitSpend.Row) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            if row.isSelf {
                Text(Ja.UnitBudget.ownSpend).font(.subheadline.weight(.semibold))
            } else {
                Button { onOpen(row.unit) } label: { Text(row.label).font(.subheadline.weight(.semibold)).wrapping() }.buttonStyle(.plain).foregroundStyle(Color.accentColor)
            }
            if let amount = row.spend.amount, let whole = total.amount {
                let spent = UnitWeekly.money(amount)
                GaugeBar(fraction: whole > 0 ? amount / whole : 0, end: Ja.UnitBudget.total(UnitWeekly.money(whole)), spoken: Ja.UnitBudget.share(spent, UnitWeekly.money(whole)))
                HStack(spacing: 8) {
                    Text(spent + (row.spend.unread.isEmpty ? "" : "*")).font(.subheadline).monospacedDigit()
                    Spacer(minLength: 0)
                    if whole > 0 { Text(percent(amount / whole)).font(.subheadline).foregroundStyle(.secondary).monospacedDigit() }
                }
            } else {
                Text(Ja.UnitBudget.noSpend).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private func percent(_ share: Double) -> String { JaFormat.percent(share * 100) }
}
#endif
