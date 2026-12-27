import AgencyAPI
import Foundation

/// The units that give more to the units below than they have, once a change is made (`web/src/pages/org-chart/ui/tabs/budget/BudgetExceeded.tsx`). The node names them in the answer to the change; the app
/// works out only the amounts to say of the change, from the answer it read before it. Told and never refused: the change is made all the same.
public struct UnitBudgetExceeded: Equatable, Identifiable, Sendable {
    public struct Amounts: Equatable, Sendable {
        public let given: Int
        public let cap: Int
    }

    public let unit: String
    public let label: String
    /// `nil` when the answer read before lacks a unit below or the budget: the unit is named and no amount is made up.
    public let amounts: Amounts?
    public var id: String { unit }

    /// What the change leaves, said for each unit the node names. `value` is the budget the change sets, or `nil` for one that takes it away.
    public static func rows(named exceeded: [String], changing unit: String, to value: Int?, in tree: UnitTree, budgets: UnitBudgets) -> [UnitBudgetExceeded] {
        func cap(of id: String) -> Int? { id == unit ? value : budgets.units.first { $0.unit == id }?.capUsd }
        return exceeded.map { id in
            let children = tree.childrenOf(id)
            let isComplete = tree.units[id] != nil && children.allSatisfy { child in budgets.units.contains { $0.unit == child } }
            let given = WireNumber.sum(children.map { cap(of: $0) ?? 0 })
            let amounts = isComplete ? cap(of: id).map { Amounts(given: given, cap: $0) } : nil
            return UnitBudgetExceeded(unit: id, label: tree.units[id]?.label ?? id, amounts: amounts)
        }
    }

    /// The title of the notice: what is true once signed, or what is true now.
    public func title(isHeld: Bool) -> String { isHeld ? Ja.UnitBudgetEditor.heldOverAllocation : Ja.UnitBudgetEditor.overAllocation }

    public func detail(isHeld: Bool) -> String? {
        amounts.map { amounts in
            let (given, cap) = (UnitWeekly.money(Double(amounts.given)), UnitWeekly.money(Double(amounts.cap)))
            return isHeld ? Ja.UnitBudgetEditor.heldOverAllocationDetail(given, cap) : Ja.UnitBudgetEditor.overAllocationDetail(given, cap)
        }
    }
}
