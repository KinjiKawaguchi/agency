import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("The chart of people and agents, rooted at a unit")
struct ChartFocusDrawingTests {
    private let chart = try! OrgChartSample.answer()

    private func ids(_ nodes: [ChartNode]) -> [String] { nodes.map(\.id) }

    @Test("a department is the root: its own nodes, the units in it as areas at the top, and nothing above it")
    func department() {
        let drawing = ChartDrawing(chart, folded: [], focus: "dev")
        #expect(drawing.root.role == .department && drawing.root.label == "Development" && drawing.root.unit?.id == "dev")
        #expect(drawing.root.head?.label == "Development lead" && drawing.root.runtimeLeadLabel == nil)
        #expect(ids(drawing.orgNodes) == ["dev/dev-lead"])
        #expect(drawing.areas.map(\.id) == ["app", "web"] && drawing.areas.allSatisfy { $0.depth == 0 })
        #expect(drawing.areas[0].children.map(\.id) == ["app-ios"] && drawing.areas[0].children[0].depth == 1)
        #expect(!drawing.allNodes.contains { $0.member.id == "alice" || $0.member.id == "bob" || $0.member.id == "erin" }, "what is outside the unit is not drawn")
        #expect(!drawing.isEmpty)
    }

    @Test("a team is the root: its people and its agents are its cards, and it has no areas")
    func team() throws {
        let drawing = ChartDrawing(chart, folded: [], focus: "web")
        #expect(drawing.root.role == .team && drawing.root.runtimeLeadLabel == "Carol")
        #expect(ids(drawing.orgNodes) == ["web/dev-lead", "web/carol"] && drawing.areas.isEmpty)
        let text = try #require(ChartAreaText(drawing.root))
        #expect(text.isTeam && text.kind == "チーム" && text.head == "リーダー: Development lead")
        #expect(text.runtimeLead == "チームのランタイムは、Carol をリーダーとしています" && text.waiting == "2 件のリクエストが待っています")
    }

    @Test("a team that holds nothing is drawn empty, and says so")
    func emptyTeam() {
        let drawing = ChartDrawing(chart, folded: [], focus: "app-ios")
        #expect(drawing.root.role == .team && drawing.isEmpty && drawing.foldable.isEmpty)
    }

    @Test("the org is the root without a focus, and for a unit the answer does not hold; its root has no text of a unit")
    func theOrg() {
        for focus in [nil, "nowhere", ""] as [String?] {
            let drawing = ChartDrawing(chart, folded: [], focus: focus)
            #expect(drawing.root.role == .organization && drawing.root.unit == nil && drawing.root.label == "Acme")
            #expect(drawing.areas.map(\.id) == ["product"] && ids(drawing.orgNodes) == ["/alice", "/erin"], "\(focus ?? "nil")")
            #expect(ChartAreaText(drawing.root) == nil)
        }
        #expect(ChartDrawing(chart, folded: []) == ChartDrawing(chart, folded: [], focus: nil))
    }

    @Test("only the units below the root can be folded: the root is always open, whatever was folded while it was not the root")
    func rootIsOpen() {
        let whole = ChartDrawing(chart, folded: [])
        #expect(whole.foldable == ["product", "dev", "app", "web", "studio"])
        let drawing = ChartDrawing(chart, folded: ["dev", "studio"], focus: "dev")
        #expect(drawing.foldable == ["app", "web"])
        #expect(drawing.folded.isEmpty, "a unit that is the root or outside it is not drawn folded")
        #expect(ids(drawing.orgNodes) == ["dev/dev-lead"] && drawing.areas.map(\.id) == ["app", "web"])
        #expect(ChartDrawing(chart, folded: ["web"], focus: "dev").folded == ["web"])
        #expect(ChartDrawing(chart, folded: ["app", "web"], focus: "dev").isAllFolded)
    }

    @Test("a line is drawn only between nodes below the root, and a line below a root that was folded ends on a card")
    func lines() {
        let drawing = ChartDrawing(chart, folded: ["dev"], focus: "dev")
        #expect(drawing.lines.map(\.id) == ["card:app/app-lead>card:dev/dev-lead", "card:web/carol>card:web/dev-lead"])
        #expect(ChartDrawing(chart, folded: [], focus: "web").lines.map(\.id) == ["card:web/carol>card:web/dev-lead"])
        #expect(ChartDrawing(chart, folded: [], focus: "app").lines.isEmpty, "the manager of the unit's head sits outside it")
        let folded = ChartDrawing(chart, folded: ["web"], focus: "dev")
        #expect(folded.lines.map(\.id) == ["card:app/app-lead>card:dev/dev-lead"], "a line inside a folded unit is not drawn")
        let whole = ChartDrawing(chart, folded: [])
        #expect(whole.lines.map(\.id).contains("card:dev/dev-lead>card:product/alice"), "the whole chart still draws the line the focused one leaves out")
    }

    @Test("a line from someone outside the root to their manager inside it is not drawn either")
    func reporterOutside() {
        let units = [
            ChartUnit(id: "x", label: "X", holds: ChartHolds(people: 1, agents: 0)),
            ChartUnit(id: "y", label: "Y", holds: ChartHolds(people: 1, agents: 0)),
        ]
        let members = [
            ChartMember(id: "member-x", label: "Xena", kind: .person, unit: "x", reportsTo: "member-y"),
            ChartMember(id: "member-y", label: "Yan", kind: .person, unit: "y"),
        ]
        let answer = OrgChartAnswer(org: "o", label: "O", version: 1, units: units, members: members)
        #expect(ChartDrawing(answer, folded: []).lines.map(\.id) == ["card:x/member-x>card:y/member-y"])
        #expect(ChartDrawing(answer, folded: [], focus: "y").lines.isEmpty)
        #expect(ChartDrawing(answer, folded: [], focus: "x").lines.isEmpty)
    }

    @Test("the links from a team's heading say that they open all of a screen, as the apps' desk and results have no team or org to scope to")
    func screenLinkWords() {
        #expect(Ja.OrgChart.everything(Ja.Tabs.people) == "メンバーの作業状況（すべて）")
        #expect(Ja.OrgChart.everything(Ja.Tabs.desk) == "あなた宛てのリクエスト（すべて）")
        #expect(Ja.OrgChart.everything(Ja.Tabs.results) == "成果（すべて）")
        #expect(!Ja.OrgChart.screenLinks.contains("このチームの"), "the group does not call them the team's pages")
    }

    @Test("the way from the top to a unit is its parents, as the answer holds them, and a unit it does not hold has none")
    func steps() {
        #expect(chart.steps(to: "app-ios")?.map(\.label) == ["Product", "Development", "App", "App for iPhone"])
        #expect(chart.steps(to: "app-ios")?.map(\.focus) == [.unit("product"), .unit("dev"), .unit("app"), .unit("app-ios")])
        #expect(chart.steps(to: "product")?.map(\.label) == ["Product"])
        #expect(chart.steps(to: "nowhere") == nil)
        let looping = OrgChartAnswer(
            org: "o", label: "O", version: 1,
            units: [
                ChartUnit(id: "a", label: "A", parent: "b", holds: ChartHolds(people: 0, agents: 0)),
                ChartUnit(id: "b", label: "B", parent: "a", holds: ChartHolds(people: 0, agents: 0)),
                ChartUnit(id: "c", label: "C", parent: "gone", holds: ChartHolds(people: 0, agents: 0)),
            ],
            members: []
        )
        #expect(looping.steps(to: "a")?.isEmpty == false, "a loop of parents ends")
        #expect(looping.steps(to: "c")?.map(\.label) == ["C"], "a parent the answer does not hold ends the way")
    }
}
