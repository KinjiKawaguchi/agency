import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("The chart of people and agents")
struct ChartDrawingTests {
    private let chart = try! OrgChartSample.answer()

    private func area(_ id: String, in drawing: ChartDrawing) -> ChartArea? {
        func find(_ areas: [ChartArea]) -> ChartArea? {
            for area in areas { if area.id == id { return area }; if let inside = find(area.children) { return inside } }
            return nil
        }
        return find(drawing.areas)
    }

    private func ids(_ nodes: [ChartNode]) -> [String] { nodes.map(\.id) }

    @Test("units are nested areas as the node nests them, and those the org put in no unit are at the top")
    func nesting() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(drawing.areas.map(\.id) == ["product"])
        #expect(drawing.areas[0].children.map(\.id) == ["dev", "studio", "labs"])
        #expect(area("dev", in: drawing)?.children.map(\.id) == ["app", "web"])
        #expect(area("app", in: drawing)?.children.map(\.id) == ["app-ios"])
        #expect(ids(drawing.top) == ["top/erin"])
    }

    @Test("an area draws its head first, then those who sit in it; a head who sits elsewhere is drawn in each unit they head")
    func nodes() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(ids(area("product", in: drawing)?.nodes ?? []) == ["product/alice"])
        #expect(ids(area("dev", in: drawing)?.nodes ?? []) == ["dev/dev-lead"])
        #expect(ids(area("web", in: drawing)?.nodes ?? []) == ["web/dev-lead", "web/carol"])
        #expect(ids(area("studio", in: drawing)?.nodes ?? []) == ["studio/bob"])
        #expect(area("labs", in: drawing)?.nodes.isEmpty == true && area("app-ios", in: drawing)?.nodes.isEmpty == true)
    }

    @Test("a head is marked in the area it heads, a head of several units in each, and the org's head as such")
    func marks() throws {
        let drawing = ChartDrawing(chart, folded: [])
        let inDev = try #require(area("dev", in: drawing)?.nodes.first)
        #expect(ChartNodeText(inDev, isTeam: false).marks == ["部長", "2 か所を兼務"])
        let inWeb = try #require(area("web", in: drawing)?.nodes.first)
        #expect(ChartNodeText(inWeb, isTeam: true).marks == ["リーダー", "2 か所を兼務"])
        let alice = try #require(area("product", in: drawing)?.nodes.first)
        #expect(ChartNodeText(alice, isTeam: false).marks == ["組織の長", "部長"])
        let carol = try #require(area("web", in: drawing)?.nodes.last)
        #expect(ChartNodeText(carol, isTeam: true).marks.isEmpty)
        #expect(ChartNodeText(carol, isTeam: true).reportsTo == "報告先: Development lead")
        #expect(ChartNodeText(carol, isTeam: true).caption == "組織のメンバー")
        #expect(ChartNodeText(inDev, isTeam: false).caption == "AI エージェント")
    }

    @Test("the only line is reports-to: to the head's drawing in the nearest unit above, else to where the head sits")
    func lines() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(Set(drawing.lines.map(\.id)) == [
            "dev/dev-lead>product/alice", "app/app-lead>dev/dev-lead", "web/carol>web/dev-lead", "studio/bob>product/alice", "top/erin>product/alice",
        ])
        #expect(drawing.lines.allSatisfy { line in drawing.allNodes.contains { $0.id == line.from } && drawing.allNodes.contains { $0.id == line.to } })
    }

    @Test("a folded unit draws neither its nodes nor what is in it, and no line to or from them")
    func folded() {
        let drawing = ChartDrawing(chart, folded: ["dev"])
        let dev = area("dev", in: drawing)
        #expect(dev?.isFolded == true && dev?.nodes.isEmpty == true && dev?.children.isEmpty == true)
        #expect(area("web", in: drawing) == nil)
        #expect(Set(drawing.lines.map(\.id)) == ["studio/bob>product/alice", "top/erin>product/alice"])
        #expect(!drawing.allNodes.contains { $0.member.id == "carol" })
    }

    @Test("a large org opens as a summary: a unit more than one level below the top is folded by default")
    func defaultFold() {
        #expect(ChartDrawing.defaultFolded(chart) == ["app", "app-ios", "web"])
        let drawing = ChartDrawing(chart, folded: ChartDrawing.defaultFolded(chart))
        #expect(area("web", in: drawing)?.isFolded == true && area("dev", in: drawing)?.isFolded == false)
        #expect(Set(drawing.lines.map(\.id)) == ["dev/dev-lead>product/alice", "studio/bob>product/alice", "top/erin>product/alice"])
    }

    @Test("an area says what it holds and what waits in it as the node says it, and nothing of waiting when the node does not")
    func areaText() throws {
        let drawing = ChartDrawing(chart, folded: [])
        let dev = ChartAreaText(try #require(area("dev", in: drawing)))
        #expect(dev.holds == "メンバー 1 人・AI エージェント 2 体" && dev.waiting == "待っているリクエスト 7 件" && !dev.isTeam)
        let studio = ChartAreaText(try #require(area("studio", in: drawing)))
        #expect(studio.waiting == nil, "a unit the node gives no number for does not say 0")
        let web = ChartAreaText(try #require(area("web", in: drawing)))
        #expect(web.isTeam && web.runtimeLead == "このチームのランタイムは、リーダーを Carol としています")
        #expect(dev.runtimeLead == nil)
        #expect(web.summary == "Web、チーム、メンバー 1 人・AI エージェント 0 体、待っているリクエスト 2 件、このチームのランタイムは、リーダーを Carol としています")
    }

    @Test("a unit whose parent the answer does not hold is drawn at the top, a member of such a unit too, and a loop of parents is not drawn for ever")
    func dangling() {
        let units = [
            ChartUnit(id: "orphan", label: "Orphan", parent: "gone", holds: ChartHolds(people: 1, agents: 0)),
            ChartUnit(id: "a", label: "A", parent: "b", holds: ChartHolds(people: 0, agents: 0)),
            ChartUnit(id: "b", label: "B", parent: "a", holds: ChartHolds(people: 0, agents: 0)),
        ]
        let members = [ChartMember(id: "x", label: "X", kind: .person, unit: "orphan"), ChartMember(id: "y", label: "Y", kind: .person, unit: "nowhere")]
        let drawing = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: units, members: members), folded: [])
        #expect(drawing.areas.map(\.id) == ["orphan"])
        #expect(ids(drawing.areas[0].nodes) == ["orphan/x"] && ids(drawing.top) == ["top/y"])
    }

    @Test("a member's kind this app does not know is drawn with no caption, and a member the chart reports to but does not hold has no line")
    func unknown() {
        let members = [ChartMember(id: "x", label: "X", kind: .unknown, reportsTo: "ghost")]
        let drawing = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: [], members: members), folded: [])
        #expect(ChartNodeText(drawing.top[0], isTeam: false).caption == nil && drawing.lines.isEmpty)
        #expect(ChartNodeText(drawing.top[0], isTeam: false).reportsTo == nil)
    }
}
