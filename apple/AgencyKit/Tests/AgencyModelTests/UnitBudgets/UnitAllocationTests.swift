@testable import AgencyAPI
@testable import AgencyModel
import Testing

@Suite("What a unit gave to the units below")
struct UnitAllocationTests {
    private let tree = UnitTree(units: [
        ChartUnit(id: "top", label: "Top", holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "dev", label: "Dev", parent: "top", holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "ops", label: "Ops", parent: "top", holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "app", label: "App", parent: "dev", holds: ChartHolds(people: 0, agents: 0)),
    ])

    private func budgets(_ rows: [UnitBudget]) -> UnitBudgets {
        UnitBudgets(org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil), units: rows)
    }

    private func row(_ unit: String, cap: Int? = nil, given: Int? = nil, isExceeded: Bool = false) -> UnitBudget {
        UnitBudget(unit: unit, capUsd: cap, spentUsd: 0, state: cap == nil ? nil : .ok, givenUsd: given, isExceeded: isExceeded)
    }

    private func allocation(_ rows: [UnitBudget]) -> UnitAllocation? { UnitAllocation.of(unit: "top", in: tree, budgets: budgets(rows)) }

    @Test("within the budget: what was given, what is left, and the bar whole at the budget")
    func within() throws {
        let split = try #require(allocation([row("top", cap: 100, given: 60), row("dev", cap: 60), row("ops"), row("app")]))
        #expect(split.summary == .within(cap: 100, given: 60, rest: 40) && split.end == 100 && !split.drawsScaleUnderRows, "the bar above the rows names the budget")
        #expect(split.rows.map(\.unit) == ["dev", "ops"] && split.rows.map(\.cap) == [60, nil])
        #expect(split.share(of: split.rows[0]) == 60 && split.share(of: split.rows[1]) == nil)
    }

    @Test("more given than the unit has is the node's word: the bar is whole at what was given and the budget is a mark inside it")
    func over() throws {
        let split = try #require(allocation([row("top", cap: 50, given: 60, isExceeded: true), row("dev", cap: 60), row("ops"), row("app")]))
        #expect(split.summary == .over(cap: 50, given: 60) && split.end == 60 && !split.drawsScaleUnderRows, "the bar above the rows names what was given")
        #expect(split.share(of: split.rows[0]) == 120)
    }

    @Test("a unit with no budget: the bar is whole at what was given, and the shares have nothing to be of")
    func uncapped() throws {
        let split = try #require(allocation([row("top", given: 60), row("dev", cap: 60), row("ops"), row("app")]))
        #expect(split.summary == .uncapped && split.end == 60 && split.drawsScaleUnderRows && split.share(of: split.rows[0]) == nil, "no bar above the rows: one scale under them")
    }

    @Test("nothing set anywhere is its own sentence, not a split of 0")
    func empty() throws {
        let split = try #require(allocation([row("top"), row("dev"), row("ops"), row("app")]))
        #expect(split.summary == .empty && split.end == 0 && !split.drawsScaleUnderRows)
    }

    @Test("a budget of 0 has no share to tell")
    func zeroBudget() throws {
        let split = try #require(allocation([row("top", cap: 0, given: 10, isExceeded: true), row("dev", cap: 10), row("ops"), row("app")]))
        #expect(split.hasNoShare && split.share(of: split.rows[0]) == nil)
    }

    @Test("an answer that lacks the unit, or one of the units below it, cannot be drawn")
    func missingRows() {
        #expect(allocation([row("dev"), row("ops")]) == nil)
        #expect(allocation([row("top"), row("dev")]) == nil)
    }

    @Test("a unit with no unit below it has an allocation with no rows")
    func leaf() {
        #expect(UnitAllocation.of(unit: "ops", in: tree, budgets: budgets([row("ops", cap: 5)]))?.rows.isEmpty == true)
    }
}
