@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Where a member is")
struct MemberPlacesTests {
    /// `dev` holds `app` and `web`; `lead` sits in `dev` and heads `dev` and `web`; `alice` sits in `app` and heads nothing; `ops` has no unit of its own.
    private static func chart() throws -> OrgChartAnswer {
        func unit(_ id: String, _ label: String, head: String? = nil) -> String {
            #"{"id":"\#(id)","label":"\#(label)","holds":{"people":0,"agents":0}\#(head.map { #","head":"\#($0)""# } ?? "")}"#
        }
        func member(_ id: String, unit: String?, heads: [String]) -> String {
            let heads = heads.map { #""\#($0)""# }.joined(separator: ",")
            return #"{"id":"\#(id)","label":"\#(id)","kind":"agent","heads":[\#(heads)]\#(unit.map { #","unit":"\#($0)""# } ?? "")}"#
        }
        let units = [unit("dev", "Development", head: "lead"), unit("app", "App"), unit("web", "Web", head: "lead")]
        let members = [member("lead", unit: "dev", heads: ["dev", "web"]), member("alice", unit: "app", heads: []), member("ops", unit: nil, heads: [])]
        let json = #"{"org":"acme","label":"Acme","version":1,"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func places(of id: String) throws -> [MemberPlace] {
        let chart = try Self.chart()
        return MemberPlaces.of(try #require(chart.members.first { $0.id == id }), in: chart)
    }

    @Test("a member in one unit, heading none, has that unit and no tag: it is the only place there is")
    func oneUnit() throws {
        let found = try places(of: "alice")
        #expect(found == [MemberPlace(unit: "app", label: "App", tags: [])])
        #expect(found.first?.tagLine == "")
    }

    @Test("the unit a member sits in is their main one and the others they head are also, with the head marked where they head it, in the chart's order")
    func mainAndAlso() throws {
        let found = try places(of: "lead")
        #expect(found.map(\.unit) == ["dev", "web"])
        #expect(found.map(\.tags) == [[Ja.UnitPerson.Where.main, Ja.UnitPerson.Where.head], [Ja.UnitPerson.Where.also, Ja.UnitPerson.Where.head]])
        #expect(found.first?.tagLine == "主務 · 責任者")
    }

    @Test("a member the chart gives no unit and no unit to head is in none, and the section is not drawn")
    func none() throws {
        #expect(try places(of: "ops").isEmpty)
    }

    @Test("a unit that only names the member as its head is a place only where they head it: the unit's own head is read from the unit")
    func headIsOfTheUnit() throws {
        let chart = try Self.chart()
        let alice = try #require(chart.members.first { $0.id == "alice" })
        #expect(MemberPlaces.of(alice, in: chart).allSatisfy { !$0.tags.contains(Ja.UnitPerson.Where.head) })
    }
}
