@testable import AgencyAPI
@testable import AgencyModel
import Testing

@Suite("What a unit's weekly budget says")
struct UnitWeeklyTests {
    private func weekly(cap: Int?, spent: Double, state: UnitBudget.State?, isPartial: Bool = false) -> UnitWeekly {
        let row = UnitBudget(unit: "dev", capUsd: cap, spentUsd: spent, state: state, isPartial: isPartial)
        let budgets = UnitBudgets(org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: spent, state: nil), units: [row])
        return UnitWeekly.of(unit: "dev", in: budgets)!
    }

    @Test("a unit the answer has no row for has no reading")
    func missingRow() {
        let budgets = UnitBudgets(org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil), units: [])
        #expect(UnitWeekly.of(unit: "dev", in: budgets) == nil)
    }

    @Test("within the budget: the bar reaches the spend and the 100% mark is at its end; what is left is told")
    func within() {
        let reading = weekly(cap: 500, spent: 125, state: .ok)
        #expect(reading.end == 500 && reading.spentFraction == 0.25 && reading.capFraction == 1)
        #expect(reading.remaining == 375 && reading.excess == nil)
    }

    @Test("past the budget: the bar is as long as the spend, the mark stands inside it, and how far past is told, never what is left")
    func over() {
        let reading = weekly(cap: 400, spent: 500, state: .over)
        #expect(reading.end == 500 && reading.spentFraction == 1 && reading.capFraction == 0.8)
        #expect(reading.excess == 100 && reading.remaining == nil)
    }

    @Test("a spend is past the budget only when it is more than it, and a unit with none is never past it")
    func pastBudget() {
        #expect(weekly(cap: 400, spent: 400.01, state: .over).isSpentPastBudget)
        #expect(!weekly(cap: 400, spent: 400, state: .over).isSpentPastBudget)
        #expect(!weekly(cap: nil, spent: 9_999, state: nil).isSpentPastBudget)
    }

    @Test("the state is the node's: a spend past the cap that the node does not call over is not told as over")
    func stateIsTheNodes() {
        let reading = weekly(cap: 400, spent: 500, state: .warning)
        #expect(!reading.isOver && reading.excess == nil)
    }

    @Test("a spend that is only a lower bound tells neither what is left nor the excess")
    func partial() {
        #expect(weekly(cap: 400, spent: 100, state: .ok, isPartial: true).remaining == nil)
        #expect(weekly(cap: 400, spent: 500, state: .over, isPartial: true).excess == nil)
    }

    @Test("an excess that rounds to $0 is not told")
    func tinyExcess() {
        #expect(weekly(cap: 400, spent: 400.2, state: .over).excess == nil)
        #expect(weekly(cap: 400, spent: 400.6, state: .over).excess == 0.6000000000000227)
    }

    @Test("a unit with no budget has no bar, no mark, and neither what is left nor an excess, and its spend stays")
    func noBudget() {
        let reading = weekly(cap: nil, spent: 40, state: nil)
        #expect(reading.cap == nil && reading.end == nil && reading.spentFraction == 0 && reading.remaining == nil && reading.excess == nil)
        #expect(reading.spent == 40)
    }

    @Test("amounts are whole dollars with a thousands separator")
    func money() {
        #expect(UnitWeekly.money(430.25) == "$430" && UnitWeekly.money(12345.5) == "$12,346" && UnitWeekly.money(0) == "$0")
    }
}
