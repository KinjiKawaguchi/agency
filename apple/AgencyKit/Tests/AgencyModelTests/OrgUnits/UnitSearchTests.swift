import AgencyAPI
import Testing

@testable import AgencyModel

@Suite("Searching the org's tree")
struct UnitSearchTests {
    private func unit(_ id: String, _ label: String, parent: String? = nil) -> ChartUnit {
        ChartUnit(id: id, label: label, parent: parent, holds: ChartHolds(people: 0, agents: 0))
    }

    private func member(_ id: String, _ label: String, unit: String?) -> ChartMember {
        ChartMember(id: id, label: label, kind: .person, unit: unit)
    }

    private func chart() -> (OrgChartAnswer, UnitTree) {
        let units = [unit("eng", "Engineering"), unit("web", "Web", parent: "eng"), unit("ios", "iOS", parent: "eng")]
        let chart = OrgChartAnswer(
            org: "acme", label: "Acme", version: 1, units: units,
            members: [member("alice", "Alice", unit: "web"), member("bob", "Bob", unit: nil), member("web-bot", "Webby", unit: "ios")]
        )
        return (chart, UnitTree(units: units))
    }

    @Test("an empty query finds nothing, and a name is found by any part of it without regard to case")
    func matching() {
        let (chart, tree) = chart()
        #expect(UnitSearch.hits(for: "  ", in: chart, tree: tree).isEmpty)
        #expect(UnitSearch.hits(for: "ENGIN", in: chart, tree: tree).map(\.label) == ["Engineering"])
        #expect(UnitSearch.hits(for: "zzz", in: chart, tree: tree).isEmpty)
    }

    @Test("units come before members, and each match names the units above it, a member's down to the unit they sit in")
    func paths() {
        let (chart, tree) = chart()
        let hits = UnitSearch.hits(for: "web", in: chart, tree: tree)
        #expect(hits.map(\.label) == ["Web", "Webby"], "the unit first, then the member")
        #expect(hits[0].target == .unit("web") && hits[0].path == ["Engineering"])
        #expect(hits[1].target == .member(id: "web-bot", place: "ios") && hits[1].path == ["Engineering", "iOS"])
        let alice = UnitSearch.hits(for: "alice", in: chart, tree: tree)[0]
        #expect(alice.path == ["Engineering", "Web"] && alice.memberKind == .person)
        let bob = UnitSearch.hits(for: "bob", in: chart, tree: tree)[0]
        #expect(bob.target == .member(id: "bob", place: UnitMembers.orgPlace) && bob.path.isEmpty, "a member the org put in no unit stands at the top")
    }

    @Test("at most 50 matches are listed")
    func limited() {
        let units = (0..<80).map { unit("u\($0)", "Unit \($0)") }
        let chart = OrgChartAnswer(org: "acme", label: "Acme", version: 1, units: units, members: [])
        #expect(UnitSearch.hits(for: "unit", in: chart, tree: UnitTree(units: units)).count == UnitSearch.limit)
    }

    @Test("a match is made a row of the tree: the units above it are unfolded and show every child, and a unit's own fold is left alone")
    func revealing() {
        let (chart, tree) = chart()
        let web = UnitSearch.hits(for: "Web", in: chart, tree: tree)[0]
        let shown = UnitSearch.revealing(web, in: tree, folded: ["eng", "web"], limits: ["eng": 1])
        #expect(shown.folded == ["web"], "Engineering is opened, Web itself is not")
        #expect(shown.limits == ["eng": 2])
        let wider = UnitSearch.revealing(web, in: tree, folded: [], limits: ["eng": 20])
        #expect(wider.limits == ["eng": 20], "a limit the owner already widened past the children is not narrowed")
        let alice = UnitSearch.hits(for: "alice", in: chart, tree: tree)[0]
        let inPlace = UnitSearch.revealing(alice, in: tree, folded: ["eng", "web"], limits: [:])
        #expect(inPlace.folded.isEmpty, "a member's rows are under the unit they sit in, so it is opened too")
        #expect(inPlace.limits["eng"] == 2 && inPlace.limits["web"] == 0)
    }
}
