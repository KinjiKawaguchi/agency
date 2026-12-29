import AgencyAPI
import Foundation

/// What the owner types as a unit's weekly budget, and what the sheet says of it (`web/src/pages/org-chart/ui/tabs/budget/budgetChanges.ts`, `budgetHint.ts`): whole US dollars, and where the amount stands
/// against what the unit above has to give. The node decides what it takes (the most, a unit with a plan, a budget that is already the one set); the app only says what cannot be one.
public enum UnitBudgetDraft {
    /// The whole dollars a draft says: digits and nothing else. The empty draft is not 0, and a sign, a fraction, an exponent or a digit of another script is not a whole-dollar input.
    public static func amount(of draft: String) -> Int? {
        guard !draft.isEmpty, draft.utf8.allSatisfy({ (48...57).contains($0) }), let value = Int(draft), WireNumber.isCount(value) else { return nil }
        return value
    }

    /// Whether the change can be sent: an amount, and not the budget the unit has already.
    public static func canSend(amount: Int?, current: Int?) -> Bool {
        guard let amount else { return false }
        return amount != current
    }

    /// What stands above the unit: nothing for the top unit, and for any other the unit above, its budget when it has one, and what its other units below were given.
    public enum Parent: Equatable, Sendable {
        case top
        case unset(label: String)
        case budget(label: String, cap: Int, others: Int)

        /// The sentence under the field.
        public var sentence: String {
            switch self {
            case .top: Ja.UnitBudgetEditor.root
            case .unset(let label): Ja.UnitBudgetEditor.parentUnset(label)
            case .budget(let label, let cap, let others): Ja.UnitBudgetEditor.parent(label, UnitWeekly.money(Double(cap)), UnitWeekly.money(Double(others)))
            }
        }

        /// The notice that the draft gives more than the unit above has; the change can be sent all the same.
        public func notice(for amount: Int?) -> String? {
            guard case .budget(_, let cap, let others) = self, let amount else { return nil }
            let total = WireNumber.adding(others, amount)
            guard total > cap else { return nil }
            return Ja.UnitBudgetEditor.draftOver(UnitWeekly.money(Double(total)), UnitWeekly.money(Double(cap)))
        }
    }

    /// The unit above `unit`; `nil` when the answer lacks the unit above or one of its units below, which is a sheet that cannot say what stands above, never one that says nothing.
    public static func parent(of unit: String, in tree: UnitTree, budgets: UnitBudgets) -> Parent? {
        guard let current = tree.units[unit] else { return nil }
        guard let parentID = current.parent else { return .top }
        guard let parent = tree.units[parentID], let row = budgets.units.first(where: { $0.unit == parentID }) else { return nil }
        var others: [Int] = []
        for sibling in tree.childrenOf(parentID) where sibling != unit {
            guard let siblingRow = budgets.units.first(where: { $0.unit == sibling }) else { return nil }
            // A unit the node answered without a budget has been given nothing.
            others.append(siblingRow.capUsd ?? 0)
        }
        guard let cap = row.capUsd else { return .unset(label: parent.label) }
        return .budget(label: parent.label, cap: cap, others: WireNumber.sum(others))
    }
}
