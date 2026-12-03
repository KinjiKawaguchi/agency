@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The tasks of a unit's タスク tab: the teams that run in the unit and under it, the tasks and the projects of their answers, the narrowings and the order of the list.
@Suite("The tasks of a unit")
struct UnitTasksModelTests {
    // MARK: Fixtures

    private func ticket(
        _ ref: String, _ status: String = "next", title: String? = nil, priority: String? = nil, assignee: String? = nil
    ) -> String {
        var fields = [#""ref":"\#(ref)""#, #""title":"\#(title ?? ref.lowercased())""#, #""status":"\#(status)""#, #""pullRequests":[]"#]
        if let priority { fields.append(#""priority":"\#(priority)","effectivePriority":"\#(priority)""#) }
        if let assignee { fields.append(#""assignee":"\#(assignee)""#) }
        return "{" + fields.joined(separator: ",") + "}"
    }

    private func epic(_ ref: String, _ status: String = "next", title: String? = nil, priority: String? = nil, assignee: String? = nil, children: [String]) -> String {
        String(ticket(ref, status, title: title, priority: priority, assignee: assignee).dropLast()) + #","children":[\#(children.joined(separator: ","))]}"#
    }

    private func team(_ id: String, epics: [String] = [], loose: [String] = []) -> TeamTickets {
        let json = #"{"org":"acme","team":"\#(id)","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epics.joined(separator: ","))],"withoutEpic":[\#(loose.joined(separator: ","))]}"#
        return try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
    }

    private func answer(_ teams: [TeamTickets], unavailable: [(String, String)] = []) -> OrgTicketsAnswer {
        OrgTicketsAnswer(
            org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: teams, unavailable: unavailable.map { TicketsUnavailable(team: $0.0, reason: $0.1) }
        )
    }

    private func unit(_ id: String, parent: String? = nil, isTeam: Bool = true) -> String {
        let team = isTeam ? #","team":{"node":"https://node.example"}"# : ""
        return #"{"id":"\#(id)","label":"\#(id.capitalized)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":null\#(team),"holds":{"people":0,"agents":0}}"#
    }

    private func tree(_ units: [String]) -> UnitTree {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[],"shape":2}"#
        return UnitTree(units: try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8)).units)
    }

    // MARK: Which teams

    @Test("a unit's teams are the teams of the units under it, the unit first and each unit before its children; a unit no harness runs is not one")
    func teams() {
        let tree = tree([unit("product", isTeam: false), unit("app", parent: "product"), unit("web", parent: "app"), unit("platform", parent: "product"), unit("lone")])
        #expect(UnitTasksScope.teams(of: "product", in: tree) == ["app", "web", "platform"])
        #expect(UnitTasksScope.teams(of: "app", in: tree) == ["app", "web"])
        #expect(UnitTasksScope.teams(of: "lone", in: tree) == ["lone"])
        #expect(UnitTasksScope.teams(of: "gone", in: tree) == [])
        #expect(UnitTasksScope.teams(of: "product", in: self.tree([unit("product", isTeam: false)])) == [], "a unit with no team below it has none")
    }

    @Test("the answer is cut to the unit's teams, and a team the answer does not have is named, with the node's reason when it gave one, and never taken for a team with nothing to do")
    func cut() {
        let whole = answer([team("app"), team("other"), team("web")], unavailable: [("platform", "its node is down")])
        let scoped = UnitTasksScope.tasks(of: whole, teams: ["app", "web", "platform", "silent"])
        #expect(scoped.teams.map(\.team) == ["app", "web"] && scoped.hasTeam)
        #expect(scoped.unavailable == [MissingTeam(team: "platform", reason: "its node is down"), MissingTeam(team: "silent", reason: nil)])
        #expect(UnitTasksScope.tasks(of: whole, teams: []).hasTeam == false, "a unit with no team has no board, which is not an empty one")
    }

    // MARK: Tasks and projects

    private var sample: [TeamTickets] {
        [
            team("app", epics: [epic("E-1", "inProgress", title: "Epic: Sign-in", priority: "high", children: [ticket("T-1", "inProgress", priority: "highest", assignee: "swe"), ticket("T-2", "done")])], loose: [ticket("T-3", "backlog", priority: "low")]),
            team("web", epics: [epic("E-2", "next", title: "feat(ui): Forms", children: [])], loose: [ticket("T-1", "next", assignee: "qa")]),
        ]
    }

    @Test("the tasks are the children of each project, then the tickets in no project, team by team; the projects are the epics; a task knows its project")
    func items() {
        let (tasks, projects) = UnitTaskItems.items(of: sample)
        #expect(tasks.map(\.key) == ["app/T-1", "app/T-2", "app/T-3", "web/T-1"], "the same reference of two teams is two tasks")
        #expect(projects.map(\.key) == ["app/E-1", "web/E-2"])
        #expect(tasks[0].project == ProjectRef(key: "app/E-1", title: "Sign-in") && tasks[2].project == nil && tasks[3].project == nil)
        #expect(tasks.map(\.team) == ["app", "app", "app", "web"])
    }

    @Test("a title loses the words a board puts in front of it, and nothing else")
    func shortTitles() {
        #expect(UnitTaskItems.shortTitle("Epic: Sign-in") == "Sign-in" && UnitTaskItems.shortTitle("epic:   Sign-in") == "Sign-in")
        #expect(UnitTaskItems.shortTitle("feat(ui): Forms") == "Forms" && UnitTaskItems.shortTitle("fix!: Crash") == "Crash")
        #expect(UnitTaskItems.shortTitle("Fix: the crash") == "Fix: the crash", "a capital is a word, not a type")
        #expect(UnitTaskItems.shortTitle("Notes: 5 things") == "Notes: 5 things" && UnitTaskItems.shortTitle("Plain") == "Plain")
    }

    @Test("the open count leaves out the finished tasks, and the page of a group says how many rows show and what the next ask adds")
    func counts() {
        #expect(UnitTaskItems.openCount(UnitTaskItems.items(of: sample).tasks) == 3)
        #expect(UnitTaskItems.page(total: 120, shown: 50) == (50, 70, 50) && UnitTaskItems.page(total: 120, shown: 100) == (100, 20, 20))
        #expect(UnitTaskItems.page(total: 30, shown: 50) == (30, 0, 0) && UnitTaskItems.page(total: 0, shown: 50) == (0, 0, 0))
    }

    @Test("the level of a priority is 4 down to 1, deferred 0, and none or a word this app does not know below it")
    func levels() {
        let levels = [TicketPriority.highest, .high, .medium, .low, .deferred, .unknown].map { UnitTaskItems.level(of: $0) }
        #expect(levels == [4, 3, 2, 1, 0, -1] && UnitTaskItems.level(of: nil) == -1)
    }

    // MARK: Order

    @Test("the groups are in the order of the states, the ones with no task left out, and the highest priority first inside one, the order the nodes gave among equals")
    func groups() {
        let tasks = UnitTaskItems.items(of: [team("t", loose: [
            ticket("A", "done"), ticket("B", "inProgress", priority: "low"), ticket("C", "inProgress", priority: "highest"), ticket("D", "inProgress", priority: "low"),
            ticket("E", "inProgress"), ticket("F", "inProgress", priority: "deferred"), ticket("G", "backlog"), ticket("H", "release"), ticket("I", "unknown"),
        ])]).tasks
        let groups = UnitTaskList.groups(of: tasks)
        #expect(groups.map(\.state) == [.inProgress, .release, .backlog, .done, .unknown], "no next group: nothing is next")
        #expect(groups[0].tasks.map(\.ticket.ref) == ["C", "B", "D", "F", "E"], "highest, low (given first), low, deferred, then none")
    }

    @Test("the projects are by state and then priority, the order the nodes gave among equals")
    func projectRows() {
        let projects = UnitTaskItems.items(of: [team("t", epics: [
            epic("A", "next", priority: "low", children: []), epic("B", "inProgress", priority: "low", children: []), epic("C", "inProgress", priority: "high", children: []),
            epic("D", "done", priority: "highest", children: []), epic("E", "next", priority: "low", children: []),
        ])]).projects
        #expect(UnitTaskList.rows(of: projects).map(\.epic.ticket.ref) == ["C", "B", "A", "E", "D"])
    }

    @Test("the board has a column for each of four states, an empty one too, the finished ones only when asked for, and one for an unknown state only when a task is in it")
    func boardColumns() {
        let none = UnitTaskItems.items(of: [team("t", loose: [ticket("A", "backlog"), ticket("B", "done")])]).tasks
        let plain = UnitTaskList.columns(of: none, showDone: false)
        #expect(plain.map(\.state) == [.inProgress, .release, .next, .backlog], "no column of the finished, and the empty ones are still there")
        #expect(plain.map(\.tasks.count) == [0, 0, 0, 1])
        #expect(UnitTaskList.columns(of: none, showDone: true).map(\.state) == [.inProgress, .release, .next, .backlog, .done])
        let strange = UnitTaskItems.items(of: [team("t", loose: [ticket("A", "inProgress", priority: "low"), ticket("B", "inProgress", priority: "high"), ticket("C", "unknown")])]).tasks
        let columns = UnitTaskList.columns(of: strange, showDone: false)
        #expect(columns.map(\.state) == [.inProgress, .release, .next, .backlog, .unknown], "no task is left off the board")
        #expect(columns[0].tasks.map(\.ticket.ref) == ["B", "A"], "the highest priority first")
        #expect(UnitTaskList.boardMost == 40)
    }

    // MARK: Narrowing

    @Test("a priority narrows by the effective priority, and none is a task with no priority or one this app does not know")
    func priorityFilter() {
        let tasks = UnitTaskItems.items(of: [team("t", loose: [ticket("A", priority: "high"), ticket("B"), ticket("C", priority: "mystery"), ticket("D", priority: "deferred")])]).tasks
        func refs(_ filter: Narrowing<TicketPriority>) -> [String] { UnitTaskList.tasks(tasks, matching: TaskFilters(priority: filter)).map(\.ticket.ref) }
        #expect(refs(.all) == ["A", "B", "C", "D"] && refs(.only(.high)) == ["A"] && refs(.only(.deferred)) == ["D"])
        #expect(refs(.none) == ["B", "C"])
    }

    @Test("an assignee narrows to a person, or to the tasks nobody holds; a person called none or all is a person")
    func assigneeFilter() {
        let tasks = UnitTaskItems.items(of: [team("t", loose: [ticket("A", assignee: "swe"), ticket("B"), ticket("C", assignee: "none"), ticket("D", assignee: "all"), ticket("E", assignee: "swe")])]).tasks
        func refs(_ filter: Narrowing<String>) -> [String] { UnitTaskList.tasks(tasks, matching: TaskFilters(assignee: filter)).map(\.ticket.ref) }
        #expect(refs(.only("swe")) == ["A", "E"] && refs(.none) == ["B"] && refs(.only("none")) == ["C"] && refs(.only("all")) == ["D"] && refs(.all).count == 5)
        #expect(UnitTaskList.assignees(of: tasks.map(\.ticket)) == ["swe", "none", "all"], "in the order they first appear, each once")
    }

    @Test("a project narrows the tasks to its own, or to the tasks in none; for the projects, to that project, and none keeps no project")
    func projectFilter() {
        let (tasks, projects) = UnitTaskItems.items(of: sample)
        func refs(_ filter: Narrowing<String>) -> [String] { UnitTaskList.tasks(tasks, matching: TaskFilters(project: filter)).map(\.key) }
        #expect(refs(.only("app/E-1")) == ["app/T-1", "app/T-2"] && refs(.none) == ["app/T-3", "web/T-1"] && refs(.all).count == 4)
        func kept(_ filter: Narrowing<String>) -> [String] { UnitTaskList.projects(projects, matching: TaskFilters(project: filter)).map(\.key) }
        #expect(kept(.all) == ["app/E-1", "web/E-2"] && kept(.only("web/E-2")) == ["web/E-2"] && kept(.none) == [])
    }

    @Test("a narrowing that no menu offers any more is dropped: a person or a project that left the answer, and no project on the projects' list")
    func offered() {
        let held = TaskFilters(assignee: .only("gone"), project: .only("app/E-1"))
        #expect(held.offered(assignees: ["swe"], projects: ["app/E-1"], showsNoProject: true) == TaskFilters(project: .only("app/E-1")), "the person left; the project stays")
        #expect(held.offered(assignees: ["gone"], projects: ["web/E-2"], showsNoProject: true) == TaskFilters(assignee: .only("gone")), "the project left; the person stays")
        let noProject = TaskFilters(priority: .only(.high), project: .none)
        #expect(noProject.offered(assignees: [], projects: [], showsNoProject: true) == noProject)
        #expect(noProject.offered(assignees: [], projects: [], showsNoProject: false) == TaskFilters(priority: .only(.high)), "the projects' list has no such choice")
        #expect(TaskFilters.none.offered(assignees: [], projects: [], showsNoProject: false) == .none && TaskFilters(assignee: .none).offered(assignees: [], projects: [], showsNoProject: false) == TaskFilters(assignee: .none))
    }

    @Test("the narrowings add up, the projects are kept by priority and assignee, and no narrowing is not narrowing")
    func combined() {
        let (tasks, projects) = UnitTaskItems.items(of: sample)
        let filters = TaskFilters(priority: .only(.highest), assignee: .only("swe"))
        #expect(UnitTaskList.tasks(tasks, matching: filters).map(\.key) == ["app/T-1"])
        #expect(UnitTaskList.projects(projects, matching: TaskFilters(priority: .only(.high))).map(\.key) == ["app/E-1"])
        #expect(UnitTaskList.projects(projects, matching: TaskFilters(assignee: .none)).map(\.key) == ["app/E-1", "web/E-2"])
        #expect(TaskFilters.none.isNarrowing == false && filters.isNarrowing && TaskFilters(project: .none).isNarrowing)
        #expect(UnitTaskList.priorityChoices.count == 7 && UnitTaskList.priorityChoices.first == .all && UnitTaskList.priorityChoices.last == Narrowing<TicketPriority>.none)
    }
}
