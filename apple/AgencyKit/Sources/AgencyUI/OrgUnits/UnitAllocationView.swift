#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What a unit gave to the units below it: the sentence of the split, a bar of what was given against the unit's budget with its 100% mark, and one line for each unit below with its budget on the
/// same scale and its share of the unit's budget. More given than the unit has is told in a notice with a rule at its left; nothing is refused.
struct UnitAllocationView: View {
    let allocation: UnitAllocation
    let onOpen: (String) -> Void

    private func money(_ amount: Int) -> String { UnitWeekly.money(Double(amount)) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            summary
            ForEach(allocation.rows) { row in line(row) }
            // With a budget the bar above the rows names the right end; without one the rows are drawn against what the unit gave, and this says so once.
            if allocation.drawsScaleUnderRows, !allocation.rows.isEmpty { GaugeScale(end: Ja.UnitBudget.givenTotal(money(allocation.given))) }
            if allocation.isExceeded, let cap = allocation.cap {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.UnitBudget.overAllocation).font(.subheadline.weight(.semibold))
                    Text(Ja.UnitBudget.overAllocationDetail(money(allocation.given), money(cap))).font(.subheadline).wrapping()
                }
                .notice(Theme.danger)
            }
        }
    }

    @ViewBuilder
    private var summary: some View {
        switch allocation.summary {
        case .empty: Text(Ja.UnitBudget.allocationEmpty).font(.subheadline).wrapping()
        case .uncapped: Text(Ja.UnitBudget.allocationUncapped).font(.subheadline).wrapping()
        case .within(let cap, let given, let rest): sentence(Ja.UnitBudget.allocationWithin(money(cap), money(given), money(rest)), cap: cap)
        case .over(let cap, let given): sentence(Ja.UnitBudget.allocationOver(money(cap), money(given)), cap: cap)
        }
    }

    private func sentence(_ text: String, cap: Int) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(text).font(.subheadline).wrapping()
            GaugeBar(
                fraction: allocation.end > 0 ? Double(allocation.given) / allocation.end : 0, fill: allocation.isExceeded ? Theme.danger : .accentColor,
                marks: [GaugeBar.Mark(fraction: allocation.end > 0 ? Double(cap) / allocation.end : 0, name: allocation.isExceeded ? Ja.UnitBudget.unitCapPercent(money(cap)) : "", color: allocation.isExceeded ? Theme.danger : .primary)],
                end: allocation.isExceeded ? Ja.UnitBudget.givenTotal(money(allocation.given)) : Ja.UnitBudget.unitCap(money(cap)), spoken: text
            )
        }
    }

    @ViewBuilder
    private func line(_ row: UnitAllocation.Row) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Button { onOpen(row.unit) } label: { Text(row.label).font(.subheadline.weight(.semibold)).wrapping() }.buttonStyle(.plain).foregroundStyle(Color.accentColor)
            if let cap = row.cap {
                GaugeBar(fraction: allocation.end > 0 ? Double(cap) / allocation.end : 0, end: "", showsScale: false, spoken: "\(row.label): \(money(cap))")
                HStack(spacing: 8) {
                    Text(money(cap)).font(.subheadline).monospacedDigit()
                    Spacer(minLength: 0)
                    if let share = allocation.share(of: row) { Text(JaFormat.percent(share)).font(.subheadline).foregroundStyle(.secondary).monospacedDigit() }
                    else if allocation.hasNoShare { Text("—").font(.subheadline).foregroundStyle(.secondary) }
                }
            } else {
                Text(Ja.UnitBudget.notSet).font(.subheadline).foregroundStyle(.secondary)
            }
        }
    }
}
#endif
