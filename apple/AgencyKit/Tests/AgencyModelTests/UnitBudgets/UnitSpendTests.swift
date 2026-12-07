@testable import AgencyAPI
@testable import AgencyModel
import Testing

@Suite("The spend of a unit, from the budgets of its teams")
struct UnitSpendTests {
    private func answer(_ spent: Double, week: String = "2026-11-30", isPartial: Bool = false) -> BudgetStatus {
        BudgetStatus(
            weekStart: week, team: BudgetPart(capUsd: nil, spentUsd: spent, state: .ok, isPartial: isPartial),
            org: BudgetPart(capUsd: nil, spentUsd: 0, state: .ok)
        )
    }

    private func reading(_ unit: String, _ spent: Double?, week: String = "2026-11-30", isPartial: Bool = false) -> TeamReading {
        TeamReading(unit: unit, answer: spent.map { answer($0, week: week, isPartial: isPartial) })
    }

    @Test("what the teams spent is added, and the week is the teams'")
    func sum() {
        let spend = UnitSpend.of([reading("a", 10.5), reading("b", 4)])
        #expect(spend.amount == 14.5 && spend.weekStart == "2026-11-30" && spend.unread.isEmpty && spend.differentWeeks == nil)
    }

    @Test("a team that was not read is named and adds nothing; a team read in part is named and its zero is no amount")
    func unread() {
        let spend = UnitSpend.of([reading("a", 10), reading("b", nil), reading("c", 0, isPartial: true)])
        #expect(spend.amount == 10 && spend.unread == ["b", "c"])
    }

    @Test("when no team was read whole there is no amount, never 0")
    func noAmount() {
        #expect(UnitSpend.of([reading("a", nil), reading("b", 0, isPartial: true)]).amount == nil)
        #expect(UnitSpend.of([]).amount == nil)
    }

    @Test("amounts of different weeks are not added: no amount, the teams that answered are named apart from the unread")
    func differentWeeks() {
        let spend = UnitSpend.of([reading("a", 10), reading("b", 5, week: "2026-11-23"), reading("c", nil)])
        #expect(spend.amount == nil && spend.differentWeeks == ["a", "b"] && spend.unread == ["c"])
    }

    @Test("the teams named are those on another week than the one most teams answered for, whether it is the older or the newer, and none is added")
    func theTeamsOnAnotherWeek() {
        let behind = UnitSpend.of([reading("a", 1), reading("b", 2), reading("c", 3), reading("d", 4, week: "2026-11-23")])
        #expect(behind.amount == nil && behind.differentWeeks == ["d"])
        let ahead = UnitSpend.of([reading("a", 1), reading("b", 2), reading("c", 3), reading("d", 4, week: "2026-12-07")])
        #expect(ahead.amount == nil && ahead.differentWeeks == ["d"])
        let oneAheadOfTwo = UnitSpend.of([reading("a", 1, week: "2026-12-07"), reading("b", 2), reading("c", 3)])
        #expect(oneAheadOfTwo.differentWeeks == ["a"])
        let oneBehindTwoOthers = UnitSpend.of([reading("a", 1), reading("b", 2, week: "2026-11-23"), reading("c", 3, week: "2026-11-23"), reading("d", 4, week: "2026-11-23")])
        #expect(oneBehindTwoOthers.differentWeeks == ["a"], "the week most teams gave leads, not the newest")
    }

    @Test("with no week that more teams answered for than another, every team that answered is named, as each one's week differs from another's")
    func noSharedWeek() {
        let twoOnTwo = UnitSpend.of([reading("a", 1), reading("b", 2, week: "2026-11-23")])
        #expect(twoOnTwo.differentWeeks == ["a", "b"])
        let threeOnThree = UnitSpend.of([reading("a", 1), reading("b", 2, week: "2026-11-23"), reading("c", 3, week: "2026-12-07")])
        #expect(threeOnThree.amount == nil && threeOnThree.differentWeeks == ["a", "b", "c"])
        let twoAndTwo = UnitSpend.of([reading("a", 1), reading("b", 2), reading("c", 3, week: "2026-11-23"), reading("d", 4, week: "2026-11-23")])
        #expect(twoAndTwo.differentWeeks == ["a", "b", "c", "d"], "two weeks tied for the most")
    }

    @Test("the week of a team read in part is not counted, and one week adds the amounts")
    func partialWeekAndOneWeek() {
        let partialOnOtherWeek = UnitSpend.of([reading("a", 1), reading("b", 2), reading("c", 0, week: "2026-11-23", isPartial: true)])
        #expect(partialOnOtherWeek.amount == 3 && partialOnOtherWeek.differentWeeks == nil && partialOnOtherWeek.unread == ["c"])
    }

    @Test("a team that spent nothing is a zero that was read")
    func readZero() {
        #expect(UnitSpend.of([reading("a", 0)]).amount == 0)
    }

    // The tree: top has a team and two children, one of which has a child with a team.
    private let tree = UnitTree(units: [
        ChartUnit(id: "top", label: "Top", team: ChartTeam(node: "https://n"), holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "dev", label: "Dev", parent: "top", holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "app", label: "App", parent: "dev", team: ChartTeam(node: "https://n"), holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "ops", label: "Ops", parent: "top", team: ChartTeam(node: "https://n"), holds: ChartHolds(people: 0, agents: 0)),
    ])

    @Test("the breakdown is the unit's own team, when it spent anything, and each unit below it with the teams under that unit")
    func breakdown() {
        let readings = [reading("top", 5), reading("app", 20), reading("ops", 10)]
        let rows = UnitSpend.breakdown(of: "top", in: tree, readings: readings)
        #expect(rows.map(\.unit) == ["top", "dev", "ops"] && rows.map(\.isSelf) == [true, false, false])
        #expect(rows.map(\.spend.amount) == [5, 20, 10] && rows.map(\.label) == ["Top", "Dev", "Ops"])
    }

    @Test("a unit's own team that spent nothing has no line, and a unit with none below has no breakdown")
    func selfRow() {
        let rows = UnitSpend.breakdown(of: "top", in: tree, readings: [reading("top", 0), reading("app", 1), reading("ops", 1)])
        #expect(rows.map(\.unit) == ["dev", "ops"])
        #expect(UnitSpend.breakdown(of: "ops", in: tree, readings: [reading("ops", 1)]).isEmpty)
    }

    @Test("a unit below that was not read has a line with no amount, not a 0")
    func unreadChild() {
        let rows = UnitSpend.breakdown(of: "top", in: tree, readings: [reading("app", nil), reading("ops", 10)])
        #expect(rows.first { $0.unit == "dev" }?.spend.amount == nil)
        #expect(rows.first { $0.unit == "dev" }?.spend.unread == ["app"])
    }

    @Test("the tab is offered when one part can be read, awaited when one is, and kept with the failure of another; else it is not")
    func access() {
        func of(_ weekly: TabAccess, _ spend: TabAccess, _ funding: TabAccess = .none) -> TabAccess {
            UnitBudgetTabAccess.of(weekly: weekly, spend: spend, funding: funding)
        }
        #expect(of(.none, .available) == .available)
        #expect(of(.loading, .available) == .available)
        #expect(of(.none, .none, .available) == .available)
        #expect(of(.loading, .none) == .loading)
        #expect(of(.none, .none, .loading) == .loading)
        #expect(of(.unknown, .none) == .unknown)
        #expect(of(.none, .none, .unknown) == .unknown)
        #expect(of(.loading, .unknown) == .loading)
        #expect(of(.none, .none) == .none)
    }
}
