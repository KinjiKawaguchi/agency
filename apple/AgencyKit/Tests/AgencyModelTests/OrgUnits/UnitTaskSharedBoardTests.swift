@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Teams that read one board list the same epics and tickets: the tab shows each item once (`web/src/units/tabs/tasks/taskModel.ts`, `keysOf` and `itemsOf`).
@Suite("A board item several teams list is shown once")
struct UnitTaskSharedBoardTests {
    // MARK: Fixtures

    private static func ticket(_ ref: String, _ title: String, _ status: String = "next") -> String {
        #"{"ref":"\#(ref)","title":"\#(title)","status":"\#(status)","pullRequests":[]}"#
    }

    private static func epic(_ ref: String, _ title: String, children: [String]) -> String {
        String(ticket(ref, title, "inProgress").dropLast()) + #","children":[\#(children.joined(separator: ","))]}"#
    }

    private static func team(_ id: String, epics: [String] = [], loose: [String] = []) -> TeamTickets {
        let json = #"{"org":"acme","team":"\#(id)","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epics.joined(separator: ","))],"withoutEpic":[\#(loose.joined(separator: ","))]}"#
        return try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
    }

    /// The same epic with two tasks, read by `app` (the whole board) and by `web` (its part of it).
    private static var shared: [TeamTickets] {
        [
            team("app", epics: [epic("app#1", "Epic: Sign-in", children: [ticket("app#2", "Form"), ticket("app#3", "Mail")])], loose: [ticket("app#9", "Loose")]),
            team("web", epics: [epic("app#1", "Epic: Sign-in (web)", children: [ticket("app#2", "Form (web)"), ticket("app#4", "Web only")])], loose: [ticket("app#9", "Loose (web)"), ticket("app#8", "Only web")]),
        ]
    }

    private static let oneNode = ["app": "https://node.example", "web": "https://node.example"]

    // MARK: Which references are one item

    @Test("two teams of one node with the same epic show it once, and its tasks once, keyed and drawn as the first team gave them")
    func mergesTheSameEpic() {
        let (tasks, projects) = UnitTaskItems.items(of: Self.shared, nodes: Self.oneNode)
        #expect(projects.map(\.key) == ["app/app#1"] && projects[0].team == "app" && projects[0].teams == ["app", "web"])
        #expect(projects[0].epic.ticket.title == "Epic: Sign-in", "the first team's answer is the one drawn")
        #expect(tasks.map(\.key) == ["app/app#2", "app/app#3", "app/app#9", "web/app#4", "web/app#8"], "each task once; a task only the second team lists keeps its own key")
        #expect(tasks.map(\.team) == ["app", "app", "app", "web", "web"])
        #expect(tasks.map(\.teams) == [["app", "web"], ["app"], ["app", "web"], ["web"], ["web"]], "a row names every team that lists it, in the unit's order")
        #expect(tasks.map(\.ticket.title) == ["Form", "Mail", "Loose", "Web only", "Only web"])
        #expect(tasks[0].project == ProjectRef(key: "app/app#1", title: "Sign-in"), "a task under a shared project is in the project the tab draws")
        #expect(tasks[3].project == ProjectRef(key: "app/app#1", title: "Sign-in"), "so is one only the second team lists, named by the first team's answer")
    }

    @Test("the counts of the tab count a shared item once: the open tasks, the projects, and the progress of a project")
    func countsOnce() {
        let (tasks, projects) = UnitTaskItems.items(of: Self.shared, nodes: Self.oneNode)
        #expect(UnitTaskItems.openCount(tasks) == 5 && projects.count == 1)
        #expect(UnitTaskItems.progress(of: projects[0]) == (done: 0, total: 2), "the progress of a shared project is the first team's, of its two tasks and not the three the teams list")
        let apart = UnitTaskItems.items(of: Self.shared)
        #expect(UnitTaskItems.openCount(apart.tasks) == 7 && apart.projects.count == 2, "and two without the merge")
    }

    @Test("the same reference on two nodes is two items, and a team whose node the chart does not give shares none")
    func nodesKeepThemApart() {
        let two = UnitTaskItems.items(of: Self.shared, nodes: ["app": "https://one.example", "web": "https://two.example"])
        #expect(two.projects.map(\.key) == ["app/app#1", "web/app#1"] && two.tasks.map(\.key) == ["app/app#2", "app/app#3", "app/app#9", "web/app#2", "web/app#4", "web/app#9", "web/app#8"])
        let unknown = UnitTaskItems.items(of: Self.shared, nodes: ["app": "https://node.example"])
        #expect(unknown.projects.count == 2 && unknown.tasks.count == 7, "no node, no sharing")
        let none = UnitTaskItems.items(of: Self.shared, nodes: [:])
        #expect(none.projects.count == 2 && none.tasks.count == 7)
    }

    @Test("an item listed twice by one team is one row, and a team that lists nothing shared changes nothing")
    func oneTeamAlone() {
        let alone = UnitTaskItems.items(of: [Self.shared[0]], nodes: Self.oneNode)
        #expect(alone.tasks.map(\.key) == ["app/app#2", "app/app#3", "app/app#9"] && alone.tasks.allSatisfy { $0.teams == ["app"] })
        let twice = Self.team("app", loose: [Self.ticket("app#5", "A"), Self.ticket("app#5", "A")])
        #expect(UnitTaskItems.items(of: [twice], nodes: Self.oneNode).tasks.map(\.teams) == [["app"]], "a team is named once")
    }

    @Test("a row names the team nearest the item, the last of those that list it")
    func nearest() {
        let (tasks, projects) = UnitTaskItems.items(of: Self.shared, nodes: Self.oneNode)
        #expect(tasks.map(\.nearestTeam) == ["web", "app", "web", "web", "web"] && projects[0].nearestTeam == "web")
    }

    // MARK: An address

    @Test("an address names a task by any team that lists it, and the row is the one the tab draws; a key no task has stays as it is")
    func addressByAnyTeam() {
        let tasks = UnitTaskItems.items(of: Self.shared, nodes: Self.oneNode).tasks
        #expect(UnitTaskItems.taskKey(in: tasks, key: "web/app#2") == "app/app#2", "named by the second team")
        #expect(UnitTaskItems.taskKey(in: tasks, key: "app/app#2") == "app/app#2")
        #expect(UnitTaskItems.taskKey(in: tasks, key: "web/app#8") == "web/app#8")
        #expect(UnitTaskItems.taskKey(in: tasks, key: "web/app#3") == "web/app#3", "web does not list app#3")
        #expect(UnitTaskItems.taskKey(in: tasks, key: "gone/x#1") == "gone/x#1")
    }

    @Test("the detail of a task opened by the second team's key is shown when the first team's row is the one the tab draws, and closes when the answer is whole and no row is it")
    func detailResolvesByAnyTeam() {
        let tasks = UnitTaskItems.items(of: Self.shared, nodes: Self.oneNode).tasks
        let byWeb = UnitTask(key: "web/app#2", team: "web", ticket: tasks[0].ticket, project: nil)
        #expect(UnitTaskDetail.resolve(key: byWeb.key, in: tasks, lastRead: byWeb, isWhole: true) == .shown(tasks[0]))
        #expect(UnitTaskDetail.resolve(key: "web/app#3", in: tasks, lastRead: byWeb, isWhole: true) == .closed)
        #expect(UnitTaskDetail.resolve(key: "web/app#3", in: tasks, lastRead: byWeb, isWhole: false) == .shown(byWeb), "an answer that did not come says nothing")
    }

    // MARK: The chart

    @Test("the node of a team is the chart's, and a unit that no harness runs has none")
    func chartNodes() throws {
        let json = #"""
        {"org":"acme","label":"Acme","version":1,"head":null,"units":[
        {"id":"product","label":"Product","parent":null,"head":null,"holds":{"people":0,"agents":0}},
        {"id":"app","label":"App","parent":"product","head":null,"team":{"node":"https://one.example"},"holds":{"people":0,"agents":0}},
        {"id":"web","label":"Web","parent":"product","head":null,"team":{"node":"https://two.example"},"holds":{"people":0,"agents":0}}],
        "members":[],"shape":2}
        """#
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
        #expect(UnitTaskItems.nodes(of: chart) == ["app": "https://one.example", "web": "https://two.example"])
    }

    @Test("the teams of a row are named one after another")
    func list() {
        #expect(JaFormat.list(["App", "Web"]) == "App、Web" && JaFormat.list(["App"]) == "App" && JaFormat.list([]) == "")
    }
}
