import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

/// An org written in units (shape 2) lets a unit be a team and hold other units: the unit is run by a harness (`team.node`) and the units under it name it as their
/// parent. The chart draws those units inside it, and says each by its label, never by its id.
@Suite("A unit that is a team and holds other units")
struct TeamUnitWithUnitsTests {
    private static let holds = ChartHolds(people: 1, agents: 1)
    private static let team = ChartTeam(node: "https://node.example")

    private func chart() -> OrgChartAnswer {
        let units = [
            ChartUnit(id: "agency-dev", label: "Agency 開発部", head: "lead", team: Self.team, holds: Self.holds),
            ChartUnit(id: "seal", label: "リクエスト画面開発チーム", parent: "agency-dev", team: Self.team, holds: Self.holds),
            ChartUnit(id: "atlas", label: "アトラスチーム", parent: "agency-dev", team: Self.team, holds: Self.holds),
            ChartUnit(id: "design", label: "デザイン", parent: "agency-dev", holds: Self.holds),
            ChartUnit(id: "other", label: "別の部", holds: Self.holds),
        ]
        let members = [
            ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "agency-dev"),
            ChartMember(id: "seal-a", label: "Seal A", kind: .agent, unit: "seal"),
            ChartMember(id: "atlas-a", label: "Atlas A", kind: .agent, unit: "atlas"),
        ]
        return OrgChartAnswer(org: "agency", label: "Agency", version: 32, units: units, members: members, shape: 2)
    }

    private func area(_ id: String, in areas: [ChartArea]) -> ChartArea? {
        for area in areas { if area.id == id { return area }; if let inside = self.area(id, in: area.children) { return inside } }
        return nil
    }

    @Test("the units that name a team as their parent are drawn inside it, not beside it, and by their labels")
    func nestedInsideTheTeam() {
        let drawing = ChartDrawing(chart(), folded: [])
        #expect(drawing.areas.map(\.id) == ["agency-dev", "other"], "only the units with no parent are at the top")
        let parent = area("agency-dev", in: drawing.areas)
        #expect(parent?.children.map(\.id) == ["seal", "atlas", "design"])
        #expect(parent?.children.map(\.unit.label) == ["リクエスト画面開発チーム", "アトラスチーム", "デザイン"], "a label, not the id")
        #expect(parent?.children.allSatisfy { $0.depth == 1 } == true)
        #expect(drawing.allNodes.map(\.id).contains("seal/seal-a"), "what sits in a unit under the team is drawn in that unit")
    }

    @Test("a chart focused on the team has its units as the areas at the top, and the team is the root")
    func focusedOnTheTeam() {
        let drawing = ChartDrawing(chart(), folded: [], focus: "agency-dev")
        #expect(drawing.root.role == .team && drawing.root.label == "Agency 開発部")
        #expect(drawing.areas.map(\.id) == ["seal", "atlas", "design"] && drawing.areas.allSatisfy { $0.depth == 0 })
        #expect(drawing.areas.map(\.unit.label) == ["リクエスト画面開発チーム", "アトラスチーム", "デザイン"])
        #expect(drawing.orgNodes.map(\.id) == ["agency-dev/lead"], "the team's own head is its card")
    }

    @Test("the team that holds units can be folded, and folded it hides them and keeps its header")
    func foldingTheTeam() {
        #expect(ChartDrawing(chart(), folded: []).foldable.contains("agency-dev"))
        let folded = ChartDrawing(chart(), folded: ["agency-dev"])
        let parent = area("agency-dev", in: folded.areas)
        #expect(parent?.isFolded == true && parent?.children.isEmpty == true && parent?.nodes.isEmpty == true)
        #expect(parent?.unit.label == "Agency 開発部")
    }
}
