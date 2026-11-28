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

    private func node(_ id: String, in drawing: ChartDrawing) -> ChartNode? { drawing.allNodes.first { $0.id == id } }

    @Test("units are nested areas as the node nests them, and the org's own area holds its head and those the org put in no unit")
    func nesting() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(drawing.areas.map(\.id) == ["product"])
        #expect(drawing.areas[0].children.map(\.id) == ["dev", "studio", "labs"])
        #expect(area("dev", in: drawing)?.children.map(\.id) == ["app", "web"])
        #expect(area("app", in: drawing)?.children.map(\.id) == ["app-ios"])
        #expect(ids(drawing.orgNodes) == ["/alice", "/erin"])
    }

    @Test("an area draws its head first (sitting there, or as a copy), then those who sit in it")
    func nodes() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(ids(area("product", in: drawing)?.nodes ?? []) == ["product/alice"])
        #expect(ids(area("dev", in: drawing)?.nodes ?? []) == ["dev/dev-lead"])
        #expect(ids(area("web", in: drawing)?.nodes ?? []) == ["web/dev-lead", "web/carol"])
        #expect(ids(area("studio", in: drawing)?.nodes ?? []) == ["studio/bob"])
        #expect(area("labs", in: drawing)?.nodes.isEmpty == true && area("app-ios", in: drawing)?.nodes.isEmpty == true)
    }

    @Test("a head sits in one area and is a copy in the others it heads, and the org's head counts the org among what they head")
    func copies() throws {
        let drawing = ChartDrawing(chart, folded: [])
        let inOrg = try #require(node("/alice", in: drawing))
        #expect(inOrg.isCopy && inOrg.role == .organization && inOrg.headsCount == 2 && inOrg.sitsIn == "Product" && inOrg.reportsToLabel == nil)
        let inProduct = try #require(node("product/alice", in: drawing))
        #expect(!inProduct.isCopy && inProduct.role == .department && inProduct.headsCount == 2)
        let inWeb = try #require(node("web/dev-lead", in: drawing))
        #expect(inWeb.isCopy && inWeb.role == .team && inWeb.sitsIn == "Development" && inWeb.reportsToLabel == nil && inWeb.headsCount == 2)
        let inDev = try #require(node("dev/dev-lead", in: drawing))
        #expect(!inDev.isCopy && inDev.role == .department && inDev.sitsIn == nil && inDev.reportsToLabel == "Alice")
        let erin = try #require(node("/erin", in: drawing))
        #expect(!erin.isCopy && erin.role == nil && erin.headsCount == 0 && erin.reportsToLabel == "Alice")
    }

    @Test("a node says what it is here, that it heads several areas, where it sits (a copy) and who it reports to (where it sits)")
    func nodeText() throws {
        let drawing = ChartDrawing(chart, folded: [])
        let orgHead = ChartNodeText(try #require(node("/alice", in: drawing)))
        #expect(orgHead.role == "組織の長" && orgHead.alsoHeads == "2 つを兼務" && orgHead.notes == ["所属: Product"])
        let unitHead = ChartNodeText(try #require(node("product/alice", in: drawing)))
        #expect(unitHead.role == "部長" && unitHead.alsoHeads == "2 つを兼務" && unitHead.notes.isEmpty)
        let agentHead = ChartNodeText(try #require(node("dev/dev-lead", in: drawing)))
        #expect(agentHead.role == "部長" && agentHead.notes == ["AI エージェント", "報告先: Alice"])
        let teamCopy = ChartNodeText(try #require(node("web/dev-lead", in: drawing)))
        #expect(teamCopy.role == "リーダー" && teamCopy.notes == ["AI エージェント", "所属: Development"])
        let carol = ChartNodeText(try #require(node("web/carol", in: drawing)))
        #expect(carol.role == "組織のメンバー" && carol.alsoHeads == nil && carol.notes == ["報告先: Development lead"])
        let plain = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: [], members: [ChartMember(id: "bot", label: "Bot", kind: .agent)]), folded: [])
        #expect(ChartNodeText(plain.orgNodes[0]).role == "AI エージェント" && ChartNodeText(plain.orgNodes[0]).notes.isEmpty)
    }

    @Test("the only line is reports-to: to the manager's drawing in the nearest area above, else where they sit")
    func lines() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(Set(drawing.lines.map(\.id)) == [
            "card:dev/dev-lead>card:product/alice", "card:app/app-lead>card:dev/dev-lead", "card:web/carol>card:web/dev-lead",
            "card:studio/bob>card:product/alice", "card:/erin>card:/alice",
        ])
    }

    @Test("a folded unit draws neither its nodes nor what is in it, and a line into it ends on its header")
    func folded() {
        let drawing = ChartDrawing(chart, folded: ["dev"])
        let dev = area("dev", in: drawing)
        #expect(dev?.isFolded == true && dev?.nodes.isEmpty == true && dev?.children.isEmpty == true)
        #expect(area("web", in: drawing) == nil)
        #expect(!drawing.allNodes.contains { $0.member.id == "carol" })
        #expect(Set(drawing.lines.map(\.id)) == ["head:dev>card:product/alice", "card:studio/bob>card:product/alice", "card:/erin>card:/alice"])
        #expect(drawing.folded == ["dev"])
    }

    @Test("the outermost folded unit that hides a node is where its line ends, and a line inside one folded unit is not drawn")
    func nestedFolds() {
        let drawing = ChartDrawing(chart, folded: ["dev", "web"])
        #expect(Set(drawing.lines.map(\.id)).contains("head:dev>card:product/alice"))
        #expect(!drawing.lines.contains { $0.from == $0.to })
        let onlyWeb = ChartDrawing(chart, folded: ["web"])
        #expect(Set(onlyWeb.lines.map(\.id)).contains("head:web>card:web/dev-lead") == false, "the card of a hidden manager is the header of the unit hiding it")
        #expect(Set(onlyWeb.lines.map(\.id)).contains("head:web>head:web") == false)
    }

    @Test("a line ends on the header of the outermost folded unit that hides it, however the units were folded: the inner one first leaves no line to its own header")
    func outermostFold() {
        let drawing = ChartDrawing(chart, folded: ["dev", "app"])
        #expect(area("app", in: drawing) == nil, "the header of a unit inside a folded one is not drawn")
        #expect(Set(drawing.lines.map(\.id)) == ["head:dev>card:product/alice", "card:studio/bob>card:product/alice", "card:/erin>card:/alice"])
        #expect(!drawing.lines.contains { $0.from == "head:app" || $0.to == "head:app" })
    }

    @Test("a manager who heads no area above the reporter is reached where they sit: a line from one unit to a member of a sibling unit")
    func managerInASiblingUnit() {
        let units = [
            ChartUnit(id: "x", label: "X", holds: ChartHolds(people: 1, agents: 0)),
            ChartUnit(id: "y", label: "Y", holds: ChartHolds(people: 1, agents: 0)),
        ]
        let members = [
            ChartMember(id: "member-x", label: "Xena", kind: .person, unit: "x", reportsTo: "member-y"),
            ChartMember(id: "member-y", label: "Yan", kind: .person, unit: "y"),
        ]
        let drawing = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: units, members: members), folded: [])
        #expect(drawing.lines.map(\.id) == ["card:x/member-x>card:y/member-y"])
    }

    @Test("a unit has something to fold when a node or an area is in it, and the chart says whether every one is folded")
    func foldable() {
        let drawing = ChartDrawing(chart, folded: [])
        #expect(drawing.foldable == ["product", "dev", "app", "web", "studio"])
        #expect(drawing.isNoneFolded && !drawing.isAllFolded)
        let all = ChartDrawing(chart, folded: Set(drawing.foldable))
        #expect(all.isAllFolded && !all.isNoneFolded)
        #expect(area("labs", in: drawing)?.isFoldable == false && area("app-ios", in: drawing)?.isFoldable == false)
        #expect(ChartDrawing(chart, folded: ["labs"]).folded.isEmpty, "a unit with nothing in it is not drawn folded")
    }

    @Test("an area says its kind and head, what it holds and what waits in it as the node says it, and nothing of waiting when the node does not")
    func areaText() throws {
        let drawing = ChartDrawing(chart, folded: [])
        let dev = ChartAreaText(try #require(area("dev", in: drawing)))
        #expect(dev.kind == "部署" && dev.head == "部長: Development lead" && !dev.isTeam)
        #expect(dev.holds == "組織のメンバー 1 人、AI エージェント 2 体" && dev.waiting == "7 件のリクエストが待っています")
        let studio = ChartAreaText(try #require(area("studio", in: drawing)))
        #expect(studio.waiting == nil, "a unit the node gives no number for does not say 0")
        #expect(studio.head == "責任者はいません")
        let web = ChartAreaText(try #require(area("web", in: drawing)))
        #expect(web.kind == "チーム" && web.head == "リーダー: Development lead" && web.isTeam)
        #expect(web.runtimeLead == "チームのランタイムは、Carol をリーダーとしています" && dev.runtimeLead == nil)
        #expect(web.summary == "Web、チーム、リーダー: Development lead、組織のメンバー 1 人、AI エージェント 0 体、2 件のリクエストが待っています、チームのランタイムは、Carol をリーダーとしています")
    }

    @Test("a unit whose parent the answer does not hold is drawn at the top, a member of such a unit in the org's area, and a loop of parents is not drawn for ever")
    func dangling() {
        let units = [
            ChartUnit(id: "orphan", label: "Orphan", parent: "gone", holds: ChartHolds(people: 1, agents: 0)),
            ChartUnit(id: "a", label: "A", parent: "b", holds: ChartHolds(people: 0, agents: 0)),
            ChartUnit(id: "b", label: "B", parent: "a", holds: ChartHolds(people: 0, agents: 0)),
        ]
        let members = [ChartMember(id: "x", label: "X", kind: .person, unit: "orphan"), ChartMember(id: "y", label: "Y", kind: .person, unit: "nowhere")]
        let drawing = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: units, members: members), folded: [])
        #expect(drawing.areas.map(\.id) == ["orphan"])
        #expect(ids(drawing.areas[0].nodes) == ["orphan/x"] && ids(drawing.orgNodes) == ["/y"])
    }

    @Test("a member's kind this app does not know is drawn with no kind, and a manager the chart does not hold has no line")
    func unknown() {
        let members = [ChartMember(id: "x", label: "X", kind: .unknown, reportsTo: "ghost")]
        let drawing = ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: [], members: members), folded: [])
        #expect(ChartNodeText(drawing.orgNodes[0]).role == nil && drawing.lines.isEmpty)
        #expect(ChartNodeText(drawing.orgNodes[0]).notes.isEmpty, "who they report to is said only when the chart holds them")
    }

    @Test("an org with nobody and no unit is empty")
    func empty() {
        #expect(ChartDrawing(OrgChartAnswer(org: "o", label: "O", version: 1, units: [], members: []), folded: []).isEmpty)
        #expect(!ChartDrawing(chart, folded: []).isEmpty)
    }
}
