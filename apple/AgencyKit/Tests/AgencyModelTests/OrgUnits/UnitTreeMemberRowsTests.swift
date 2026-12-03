@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The people and agents among the rows of the tree (agency#1577): under their unit, a level further in, the lead first; the org's own before every unit; folded away with their
/// unit; and a unit that holds only members is one that can be folded.
@Suite("The members among the unit rows")
struct UnitTreeMemberRowsTests {
    private func unit(_ id: String, parent: String? = nil) -> ChartUnit {
        ChartUnit(id: id, label: id.uppercased(), parent: parent, holds: ChartHolds(people: 0, agents: 0))
    }

    private func person(_ id: String, place: String) -> UnitMember {
        let json = #"{"id":"\#(id)","label":"\#(id)","kind":"person","unit":null,"heads":[]}"#
        let member = try! JSONDecoder().decode(ChartMember.self, from: Data(json.utf8))
        return UnitMember(member: member, isLead: false, isCopy: false, sitsIn: nil, state: nil, talk: nil, place: place)
    }

    private func rows(_ units: [ChartUnit], members: [String: [UnitMember]], folded: Set<String> = []) -> [UnitRow] {
        UnitLayout.rows(of: UnitTree(units: units), folded: folded, limits: [:], members: { members[$0] ?? [] })
    }

    @Test("a unit is followed by its members, a level further in, and then by its children")
    func underTheUnit() {
        let list = rows([unit("a"), unit("b", parent: "a")], members: ["a": [person("ann", place: "a")], "b": [person("bob", place: "b")]])
        #expect(list.map(\.id) == ["unit:a", "member:a/ann", "unit:b", "member:b/bob"])
        #expect(list.map(\.depth) == [0, 1, 1, 2])
    }

    @Test("the members of the org itself come first, at the top level, before the first unit")
    func ofTheOrg() {
        let list = rows([unit("a")], members: [UnitMembers.orgPlace: [person("owner", place: UnitMembers.orgPlace)], "a": []])
        #expect(list.map(\.id) == ["member:/owner", "unit:a"])
        #expect(list.map(\.depth) == [0, 0])
    }

    @Test("folding a unit takes its members away with its children, and a unit with only members can be folded")
    func folded() {
        let members = ["a": [person("ann", place: "a")]]
        #expect(rows([unit("a")], members: members).first == .unit(id: "a", depth: 0, hasChildren: true, isOpen: true), "members alone make a unit foldable")
        let closed = rows([unit("a")], members: members, folded: ["a"])
        #expect(closed == [.unit(id: "a", depth: 0, hasChildren: true, isOpen: false)])
        #expect(rows([unit("a")], members: [:]).first == .unit(id: "a", depth: 0, hasChildren: false, isOpen: true))
    }

    @Test("a member's row is of the unit it stands under and is on that unit's way, a unit's own row is not, so that the stack above a member includes their unit")
    func way() {
        let ann = UnitRow.member(person("ann", place: "a"), depth: 1)
        #expect(ann.unit == "a" && ann.isOnItsUnitsWay && ann.depth == 1)
        #expect(!UnitRow.unit(id: "a", depth: 0, hasChildren: false, isOpen: true).isOnItsUnitsWay)
        #expect(UnitRow.more(parent: "a", depth: 1, rest: 3).isOnItsUnitsWay)
    }

    @Test("a member heading two places is two rows with two ids")
    func twoPlaces() {
        #expect(person("ann", place: "a").id != person("ann", place: "b").id)
        #expect(UnitRow.member(person("ann", place: "a"), depth: 1).id != UnitRow.member(person("ann", place: "b"), depth: 1).id)
    }
}
