import AgencyAPI
import Foundation

/// What a unit has given to the units directly below it (`web/src/pages/org-chart/ui/tabs/budget/allocationModel.ts`): the node's `capUsd` and `givenUsd` of the unit and of each unit below, on one scale. The
/// node says whether more was given than the unit has (`isExceeded`), which is told and never refused; the app works out neither that nor a state.
public struct UnitAllocation: Equatable, Sendable {
    public struct Row: Equatable, Sendable, Identifiable {
        public let unit: String
        public let label: String
        /// The budget of the unit below; `nil` for one that has none, which is not a budget of $0.
        public let cap: Int?
        public var id: String { unit }
    }

    /// What the sentence above the bar says.
    public enum Summary: Equatable, Sendable {
        /// The unit has no budget and none of the units below has one.
        case empty
        /// The unit has no budget: the bar's end is what was given.
        case uncapped
        case within(cap: Int, given: Int, rest: Int)
        case over(cap: Int, given: Int)
    }

    /// The unit's own budget; `nil` for a unit with none.
    public let cap: Int?
    /// What it gave to the units below; 0 only when the node gave no sum because none below has a budget.
    public let given: Int
    public let isGivenKnown: Bool
    public let isExceeded: Bool
    public let rows: [Row]

    /// The unit's row and the rows of its children; `nil` when the answer lacks one of them: a split that cannot be drawn is a failed read, never a split of nothing.
    public static func of(unit: String, in tree: UnitTree, budgets: UnitBudgets) -> UnitAllocation? {
        guard let own = budgets.units.first(where: { $0.unit == unit }) else { return nil }
        var rows: [Row] = []
        for child in tree.childrenOf(unit) {
            guard let row = budgets.units.first(where: { $0.unit == child }) else { return nil }
            rows.append(Row(unit: child, label: tree.units[child]?.label ?? child, cap: row.capUsd))
        }
        return UnitAllocation(cap: own.capUsd, given: own.givenUsd ?? 0, isGivenKnown: own.givenUsd != nil, isExceeded: own.isExceeded, rows: rows)
    }

    /// What the bars are whole at: the budget, or what was given when that is more, or when the unit has no budget.
    public var end: Double { Double(max(cap ?? given, given)) }

    public var summary: Summary {
        guard let cap else { return isGivenKnown ? .uncapped : .empty }
        return isExceeded ? .over(cap: cap, given: given) : .within(cap: cap, given: given, rest: cap - given)
    }

    /// Whether one scale is drawn under the rows. With a budget the bar above the rows names the right end (the budget, or what the unit gave when that is more), and a scale under the
    /// rows would say it again; with no budget there is no such bar, and the rows are drawn against what the unit gave, which the scale says once.
    public var drawsScaleUnderRows: Bool { summary == .uncapped }

    /// The unit below's share of the unit's budget, in percent; `nil` with no budget of its own or none for the unit, and for a unit whose budget is 0, whose share has no meaning.
    public func share(of row: Row) -> Double? {
        guard let rowCap = row.cap, let cap, cap > 0 else { return nil }
        return Double(rowCap) / Double(cap) * 100
    }

    /// Whether the shares are not told because the unit's own budget is 0.
    public var hasNoShare: Bool { cap == 0 }
}
