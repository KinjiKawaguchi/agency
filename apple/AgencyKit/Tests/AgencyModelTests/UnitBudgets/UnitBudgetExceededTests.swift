@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The units that give more than they have once a budget changes")
struct UnitBudgetExceededTests {
    private static let tree = UnitTree(units: [
        ChartUnit(id: "top", label: "Top", parent: nil, team: nil, holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "dev", label: "Dev", parent: "top", team: nil, holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "ops", label: "Ops", parent: "top", team: nil, holds: ChartHolds(people: 0, agents: 0)),
    ])

    private static func budgets(_ caps: [String: Int?]) -> UnitBudgets {
        UnitBudgets(
            org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil),
            units: caps.map { UnitBudget(unit: $0.key, capUsd: $0.value, spentUsd: 0, state: nil) }
        )
    }

    @Test("the amounts are what the units below are given with the change made, against the unit's own budget")
    func amounts() {
        let rows = UnitBudgetExceeded.rows(named: ["top"], changing: "dev", to: 900, in: Self.tree, budgets: Self.budgets(["top": 1000, "dev": 300, "ops": 200]))
        #expect(rows == [UnitBudgetExceeded(unit: "top", label: "Top", amounts: .init(given: 1100, cap: 1000))])
    }

    @Test("taking a budget away counts it as nothing given, and the unit changed has no budget to say")
    func removed() {
        let budgets = Self.budgets(["top": 1000, "dev": 300, "ops": 200])
        let above = UnitBudgetExceeded.rows(named: ["top"], changing: "dev", to: nil, in: Self.tree, budgets: budgets)
        #expect(above.first?.amounts == .init(given: 200, cap: 1000))
        let itself = UnitBudgetExceeded.rows(named: ["dev"], changing: "dev", to: nil, in: Self.tree, budgets: budgets)
        #expect(itself.first?.amounts == nil)
    }

    @Test("a unit below with no budget was given nothing; one the answer lacks leaves the amounts unsaid")
    func unread() {
        let none = UnitBudgetExceeded.rows(named: ["top"], changing: "dev", to: 1200, in: Self.tree, budgets: Self.budgets(["top": 1000, "dev": 300, "ops": nil]))
        #expect(none.first?.amounts == .init(given: 1200, cap: 1000))
        let lacking = UnitBudgetExceeded.rows(named: ["top"], changing: "dev", to: 1200, in: Self.tree, budgets: Self.budgets(["top": 1000, "dev": 300]))
        #expect(lacking == [UnitBudgetExceeded(unit: "top", label: "Top", amounts: nil)])
    }

    @Test("a unit that is not in the tree is named by its id with no amount, and the node's list is kept in its order")
    func unknown() {
        let rows = UnitBudgetExceeded.rows(named: ["gone", "top"], changing: "dev", to: 1, in: Self.tree, budgets: Self.budgets(["top": 1, "dev": 1, "ops": 1, "gone": 5]))
        #expect(rows.map(\.unit) == ["gone", "top"])
        #expect(rows[0] == UnitBudgetExceeded(unit: "gone", label: "gone", amounts: nil))
    }

    @Test("the notice says what will be true once signed for a held change, and what is true for a signed one")
    func words() {
        let row = UnitBudgetExceeded(unit: "top", label: "Top", amounts: .init(given: 1100, cap: 1000))
        #expect(row.title(isHeld: true) == Ja.UnitBudgetEditor.heldOverAllocation)
        #expect(row.title(isHeld: false) == Ja.UnitBudgetEditor.overAllocation)
        #expect(row.detail(isHeld: true) == Ja.UnitBudgetEditor.heldOverAllocationDetail("$1,100", "$1,000"))
        #expect(row.detail(isHeld: false) == Ja.UnitBudgetEditor.overAllocationDetail("$1,100", "$1,000"))
        #expect(UnitBudgetExceeded(unit: "top", label: "Top", amounts: nil).detail(isHeld: true) == nil)
    }
}
