@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The seats no one has taken among the rows of the tree: under their unit after its people and agents, the ones in no unit at the top; no row and no count where the node
/// does not say the seats.
@Suite("The seats among the unit rows")
struct UnitSeatRowsTests {
    private func unit(_ id: String, parent: String? = nil) -> ChartUnit {
        ChartUnit(id: id, label: id.uppercased(), parent: parent, holds: ChartHolds(people: 0, agents: 0))
    }

    private func person(_ id: String, place: String) -> UnitMember {
        UnitMember(member: ChartMember(id: id, label: id, kind: .person), isLead: false, isCopy: false, sitsIn: nil, state: nil, talk: nil, place: place)
    }

    private func chart(seats: [ChartSeat]?) -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, units: [unit("a"), unit("b", parent: "a")], members: [], seats: seats)
    }

    private func rows(_ chart: OrgChartAnswer, members: [String: [UnitMember]] = [:], folded: Set<String> = []) -> [UnitRow] {
        let seats = UnitSeats.all(in: chart)
        return UnitLayout.rows(of: UnitTree(units: chart.units), folded: folded, limits: [:], members: { members[$0] ?? [] }, seats: { seats[$0] ?? [] })
    }

    @Test("a unit's seats follow its members and come before its children, in the chart's order")
    func underTheUnit() {
        let made = chart(seats: [ChartSeat(id: "zoe", label: "Zoe", unit: "a"), ChartSeat(id: "cal", label: "Cal", unit: "b"), ChartSeat(id: "amy", label: "Amy", unit: "a")])
        let list = rows(made, members: ["a": [person("ann", place: "a")]])
        #expect(list.map(\.id) == ["unit:a", "member:a/ann", "seat:zoe", "seat:amy", "unit:b", "seat:cal"])
        #expect(list.map(\.depth) == [0, 1, 1, 1, 1, 2])
    }

    @Test("a seat placed in no unit is at the top level, after the org's own members and before the first unit")
    func ofTheOrg() {
        let list = rows(chart(seats: [ChartSeat(id: "gil", label: "Gil")]), members: [UnitMembers.orgPlace: [person("owner", place: UnitMembers.orgPlace)]])
        #expect(list.map(\.id) == ["member:/owner", "seat:gil", "unit:a", "unit:b"])
        #expect(list.map(\.depth) == [0, 0, 0, 1])
    }

    @Test("folding a unit takes its seats away, and a unit with only seats can be folded")
    func folded() {
        let one = OrgChartAnswer(org: "acme", label: "Acme", version: 1, units: [unit("a")], members: [], seats: [ChartSeat(id: "cal", label: "Cal", unit: "a")])
        #expect(rows(one).first == .unit(id: "a", depth: 0, hasChildren: true, isOpen: true))
        #expect(rows(one, folded: ["a"]) == [.unit(id: "a", depth: 0, hasChildren: true, isOpen: false)])
    }

    @Test("a seat's row is on its unit's way, so that the stack above it includes the unit")
    func way() {
        let row = UnitRow.seat(ChartSeat(id: "cal", label: "Cal", unit: "a"), depth: 1)
        #expect(row.unit == "a" && row.isOnItsUnitsWay && row.depth == 1)
        #expect(UnitRow.seat(ChartSeat(id: "gil", label: "Gil"), depth: 0).unit == UnitMembers.orgPlace)
    }

    @Test("the count is the number of seats; there is none to say where the org has none or the node does not say")
    func count() {
        #expect(UnitSeats.count(in: chart(seats: [ChartSeat(id: "cal", label: "Cal", unit: "a"), ChartSeat(id: "gil", label: "Gil")])) == 2)
        #expect(UnitSeats.count(in: chart(seats: [])) == nil)
        #expect(UnitSeats.count(in: chart(seats: nil)) == nil)
        #expect(rows(chart(seats: nil)).map(\.id) == ["unit:a", "unit:b"])
    }
}
