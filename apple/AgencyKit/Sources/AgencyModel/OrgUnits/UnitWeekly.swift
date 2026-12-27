import AgencyAPI
import Foundation

/// What the weekly region of a unit's 予算 tab says of one unit (`web/src/pages/org-chart/ui/tabs/budget/UnitWeekly.tsx`): what was spent this week against the unit's budget, as the node worked it out. The
/// state and the excess are the node's (`UnitBudget.state`, `isExceeded` is of the split below and not of the spend); the app compares nothing but what it draws, the 100% mark and the amounts
/// that are shown.
public struct UnitWeekly: Equatable, Sendable {
    public let weekStart: String
    public let spent: Double
    /// The unit's weekly budget; `nil` for a unit with none, which is not one of $0.
    public let cap: Int?
    public let isOver: Bool
    /// The usage of a team could not be read: `spent` is a lower bound, never an exact amount.
    public let isPartial: Bool

    /// The unit's row of the answer; `nil` when the answer has no row for it (a unit that left the chart in a later read).
    public static func of(unit: String, in budgets: UnitBudgets) -> UnitWeekly? {
        budgets.units.first { $0.unit == unit }.map {
            UnitWeekly(weekStart: budgets.weekStart, spent: $0.spentUsd, cap: $0.capUsd, isOver: $0.state == .over, isPartial: $0.isPartial)
        }
    }

    /// What the bar is whole at: the budget, or what was spent when that is more, so that the bar is never wider than its track.
    public var end: Double? { cap.map { max(Double($0), spent) } }

    /// How far the spend reaches along the bar, 0 to 1.
    public var spentFraction: Double { end.map { $0 > 0 ? spent / $0 : 0 } ?? 0 }

    /// Where the budget's 100% mark stands along the bar.
    public var capFraction: Double {
        guard let cap, let end, end > 0 else { return 0 }
        return Double(cap) / end
    }

    /// Whether the spend is more than the budget, which the bar is then made longer for.
    public var isSpentPastBudget: Bool {
        guard let cap else { return false }
        return spent > Double(cap)
    }

    /// What is left of the budget, shown for a spend that is within it and known to be whole.
    public var remaining: Double? {
        guard let cap, !isPartial, !isOver else { return nil }
        return max(0, Double(cap) - spent)
    }

    /// How far past the budget the spend is, shown when it is over it, is known to be whole and the amount is one that is told as more than $0.
    public var excess: Double? {
        guard let cap, !isPartial, isOver, spent - Double(cap) > 0, Self.money(spent - Double(cap)) != "$0" else { return nil }
        return spent - Double(cap)
    }

    /// An amount of dollars in whole dollars, as this tab says them.
    public static func money(_ usd: Double) -> String { "$" + JaFormat.integer(WireNumber.rounded(usd)) }
}
