import AgencyAPI
import Testing

@testable import AgencyModel

@Suite("The crumbs of a unit's page")
struct UnitCrumbsTests {
    private func path(_ depth: Int) -> [ChartUnit] {
        (0..<depth).map { ChartUnit(id: "u\($0)", label: "U\($0)", parent: $0 == 0 ? nil : "u\($0 - 1)", holds: ChartHolds(people: 0, agents: 0)) }
    }

    @Test("a top unit has no crumbs, and a unit shows each ancestor from the highest down")
    func shallow() {
        #expect(UnitCrumbs(path: path(1)).isEmpty)
        #expect(UnitCrumbs(path: []).isEmpty)
        let crumbs = UnitCrumbs(path: path(3))
        #expect(crumbs.shown.map(\.id) == ["u0", "u1"] && crumbs.hidden == 0)
    }

    @Test("five levels, the unit's own included, are all shown; past five the highest are folded into a count")
    func folds() {
        let five = UnitCrumbs(path: path(5))
        #expect(five.shown.map(\.id) == ["u0", "u1", "u2", "u3"] && five.hidden == 0)
        let six = UnitCrumbs(path: path(6))
        #expect(six.shown.map(\.id) == ["u1", "u2", "u3", "u4"] && six.hidden == 1)
        let nine = UnitCrumbs(path: path(9))
        #expect(nine.shown.map(\.id) == ["u4", "u5", "u6", "u7"] && nine.hidden == 4, "the nearest ancestors stay, the parent last")
    }
}
