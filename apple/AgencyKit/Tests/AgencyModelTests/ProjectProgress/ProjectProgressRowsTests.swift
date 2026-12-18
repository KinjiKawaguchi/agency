@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The bars of each project's progress, as rows")
struct ProjectProgressRowsTests {
    private static func pull(_ repo: String, _ number: Int) -> OpenPullRequest { OpenPullRequest(repo: repo, number: number, title: "t") }

    private static func project(_ team: String, _ ref: String, title: String? = nil, status: TicketStatus = .inProgress, pulls: [OpenPullRequest] = [], children: [Ticket] = []) -> UnitProject {
        let epic = TicketEpic(ticket: Ticket(ref: ref, title: title ?? "Epic: \(ref) work", status: status, pullRequests: pulls), children: children)
        return UnitProject(key: UnitTaskItems.key(team: team, ref: ref), team: team, epic: epic)
    }

    private static func answer(_ projects: [String], unavailable: [String] = [], windows: [Int] = [1, 3, 5, 12, 24]) throws -> ProjectsProgress {
        let down = unavailable.map { #"{"team":"\#($0)","reason":"down"}"# }.joined(separator: ",")
        let json = #"{"org":"acme","generatedAt":"2026-12-07T12:00:00Z","windowHours":\#(windows),"projects":[\#(projects.joined(separator: ","))],"unavailable":[\#(down)]}"#
        return try JSONDecoder().decode(ProjectsProgress.self, from: Data(json.utf8))
    }

    /// A project of the answer; `done` is the tasks that became done in each window, which a node that lists `projectDoneWindows` gives.
    private static func moved(_ team: String, _ ref: String, _ counts: [Int], at last: String, done: [Int]? = nil) -> String {
        let split = done.map { #","doneIn24Hours":\#($0.reduce(0, +)),"doneCounts":\#($0)"# } ?? ""
        return #"{"team":"\#(team)","project":"\#(ref)","counts":\#(counts),"lastAt":"\#(last)"\#(split)}"#
    }

    private static func done(_ ref: String) -> Ticket { Ticket(ref: ref, title: ref, status: .done, pullRequests: []) }
    private static func open(_ ref: String) -> Ticket { Ticket(ref: ref, title: ref, status: .next, pullRequests: []) }

    @Test("the projects that moved come first, the most recent first, then the others in the list's order; a project the node does not list has zeros in every window")
    func order() throws {
        let projects = [Self.project("app", "app#1"), Self.project("app", "app#2"), Self.project("app", "app#3"), Self.project("app", "app#4")]
        let answer = try Self.answer([
            Self.moved("app", "app#3", [1, 0, 0, 0, 0], at: "2026-12-07T11:55:00Z", done: [0, 0, 0, 0, 0]), Self.moved("app", "app#2", [0, 0, 0, 2, 0], at: "2026-12-07T05:00:00Z", done: [0, 0, 0, 0, 0]),
        ])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        #expect(rows.map(\.ref) == ["app#3", "app#2", "app#1", "app#4"])
        #expect(rows[0].bar.byWindow == [0, 0, 0, 0, 0] && rows[0].sinceSeconds == 300)
        #expect(rows[1].sinceSeconds == 7 * 3_600)
        #expect(rows[2].bar.byWindow == [0, 0, 0, 0, 0] && rows[2].sinceSeconds == nil)
        #expect(rows[0].title == "app#3 work", "the epic's words in front of the title are left out")
    }

    @Test("a project is stalled when nothing moved for 3 hours or more, or in any window; one that moved within 3 hours is not")
    func stalled() throws {
        let projects = [Self.project("app", "app#1"), Self.project("app", "app#2"), Self.project("app", "app#3"), Self.project("app", "app#4")]
        let answer = try Self.answer([
            Self.moved("app", "app#1", [1, 0, 0, 0, 0], at: "2026-12-07T09:00:01Z"), Self.moved("app", "app#2", [0, 1, 0, 0, 0], at: "2026-12-07T09:00:00Z"),
            Self.moved("app", "app#3", [0, 0, 0, 0, 1], at: "2026-12-07T01:00:00Z"),
        ])
        let byRef = Dictionary(uniqueKeysWithValues: ProjectProgressRows.rows(of: projects, answer: answer).map { ($0.ref, $0) })
        #expect(byRef["app#1"]?.isStalled == false && byRef["app#2"]?.isStalled == true && byRef["app#3"]?.isStalled == true)
        #expect(byRef["app#4"]?.isStalled == true, "no item in any window is a stall too")
    }

    @Test("a team that could not be read has no split and no stall: it is not said to have stood still, and a project of another team is read")
    func unread() throws {
        let projects = [Self.project("app", "app#1"), Self.project("web", "web#1")]
        let answer = try Self.answer([Self.moved("web", "web#1", [3, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z", done: [0, 2, 0, 0, 0])], unavailable: ["app"])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        let unreadRow = try #require(rows.first { $0.team == "app" })
        #expect(!unreadRow.isRead && unreadRow.bar.byWindow == nil && !unreadRow.isStalled && unreadRow.sinceSeconds == nil)
        #expect(rows.first { $0.team == "web" }?.bar.byWindow == [0, 0, 0, 0, 0], "the project of web is not the one the answer lists, and that team was read: the node's zeros")
    }

    @Test("a project in the answer that is not in the unit's list is not drawn, and the same ref of another team is another project")
    func joinedByTeamAndRef() throws {
        let projects = [Self.project("app", "p#1")]
        let answer = try Self.answer([
            Self.moved("web", "p#1", [9, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z", done: [4, 0, 0, 0, 0]), Self.moved("app", "gone#1", [9, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z", done: [4, 0, 0, 0, 0]),
        ])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        #expect(rows.count == 1 && rows[0].bar.byWindow == [0, 0, 0, 0, 0] && rows[0].sinceSeconds == nil)
    }

    @Test("the pull requests waiting are those of the project and its tasks, each counted once")
    func waiting() throws {
        let task = Ticket(ref: "app#2", title: "t", status: .next, pullRequests: [Self.pull("o/r", 7), Self.pull("o/r", 8)])
        let projects = [Self.project("app", "app#1", pulls: [Self.pull("o/r", 7)], children: [task])]
        let rows = ProjectProgressRows.rows(of: projects, answer: try Self.answer([]))
        #expect(rows[0].waiting == 2)
        let other = [Self.project("app", "app#1", pulls: [Self.pull("o/a", 7)], children: [task])]
        #expect(ProjectProgressRows.rows(of: other, answer: try Self.answer([]))[0].waiting == 3, "the same number in another repository is another pull request")
    }

    @Test("the frame is all the tasks, and the done ones are split by the window each became done in, held to the done tasks, the rest before the windows")
    func taskBar() throws {
        let split = ProjectTaskBar(done: 9, whole: 14, doneCounts: [1, 0, 0, 2, 0])
        #expect(split.byWindow == [1, 0, 0, 2, 0] && split.before == 6 && split.whole == 14 && split.done == 9)
        let empty = ProjectTaskBar(done: 0, whole: 0, doneCounts: [0, 0, 0, 0, 0])
        #expect(empty.byWindow == [0, 0, 0, 0, 0] && empty.before == 0 && empty.whole == 0, "a project with no task has an empty frame")
        let held = ProjectTaskBar(done: 2, whole: 5, doneCounts: [3, 0, 0, 0, 0])
        #expect(held.byWindow == [2, 0, 0, 0, 0] && held.before == 0, "the two answers are read at different times: the count is held to the done tasks")
        let recent = ProjectTaskBar(done: 5, whole: 5, doneCounts: [3, 4, 0, 0, 0])
        #expect(recent.byWindow == [3, 2, 0, 0, 0] && recent.before == 0, "the most recent window is held first")
        let none = ProjectTaskBar(done: 9, whole: 14, doneCounts: nil)
        #expect(none.byWindow == nil && none.before == 9, "no split: every done task is the one unsplit part, and no 0 is made up")
    }

    @Test("the parts of a bar run from the left: before the windows, then each window that has tasks, the oldest first; no split is one unsplit part")
    func parts() {
        #expect(ProjectProgressRows.parts(of: ProjectTaskBar(done: 6, whole: 7, doneCounts: [2, 0, 1, 0, 0])) == [.before(tasks: 3), .window(index: 2, tasks: 1), .window(index: 0, tasks: 2)])
        #expect(ProjectProgressRows.parts(of: ProjectTaskBar(done: 2, whole: 7, doneCounts: [2, 0, 0, 0, 0])) == [.window(index: 0, tasks: 2)], "nothing before the windows is no part")
        #expect(ProjectProgressRows.parts(of: ProjectTaskBar(done: 4, whole: 7, doneCounts: nil)) == [.unsplit(tasks: 4)])
        #expect(ProjectProgressRows.parts(of: ProjectTaskBar(done: 0, whole: 7, doneCounts: nil)).isEmpty)
        #expect(ProjectProgressRows.parts(of: ProjectTaskBar(done: 0, whole: 0, doneCounts: [0, 0, 0, 0, 0])).isEmpty)
    }

    @Test("a row's bar takes the tasks from the unit's tickets and the split from the node, and says the day only when the node split them")
    func barOfARow() throws {
        let tasks = [Self.done("app#2"), Self.done("app#3"), Self.open("app#4")]
        let projects = [Self.project("app", "app#1", children: tasks)]
        let split = try Self.answer([Self.moved("app", "app#1", [1, 0, 0, 0, 0], at: "2026-12-07T11:55:00Z", done: [1, 0, 1, 0, 0])])
        let row = ProjectProgressRows.rows(of: projects, answer: split)[0]
        #expect(row.bar == ProjectTaskBar(done: 2, whole: 3, doneCounts: [1, 0, 1, 0, 0]))
        #expect(ProjectProgressRows.caption(of: row.bar) == "完了 2 / 3")
        #expect(ProjectProgressRows.barLabel(of: row).hasSuffix("タスク 3 件のうち 2 件が完了、うち 2 件はこの 24 時間"))
        let none = ProjectProgressRows.rows(of: projects, answer: try Self.answer([Self.moved("app", "app#1", [1, 0, 0, 0, 0], at: "2026-12-07T11:55:00Z")]))[0]
        #expect(none.bar == ProjectTaskBar(done: 2, whole: 3, doneCounts: nil))
        #expect(ProjectProgressRows.barLabel(of: none).hasSuffix("タスク 3 件のうち 2 件が完了") && !ProjectProgressRows.barLabel(of: none).contains("24 時間"))
    }

    @Test("a split is drawn only when the node gave it for every project it listed, not even for the ones it does not list")
    func splitIsAllOrNothing() throws {
        let projects = [Self.project("app", "app#1", children: [Self.done("app#9")]), Self.project("app", "app#2"), Self.project("app", "app#3")]
        let mixed = try Self.answer([
            Self.moved("app", "app#1", [1, 0, 0, 0, 0], at: "2026-12-07T11:55:00Z", done: [1, 0, 0, 0, 0]), Self.moved("app", "app#2", [1, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z"),
        ])
        #expect(ProjectProgressRows.rows(of: projects, answer: mixed).map(\.bar.byWindow) == [nil, nil, nil])
    }

    @Test("a project that two teams list is one row with the counts of the first of them that was read, and it is read when either was")
    func sharedProject() throws {
        func shared(_ teams: [String]) -> UnitProject {
            let epic = TicketEpic(ticket: Ticket(ref: "app#1", title: "Epic: Sign-in", status: .inProgress, pullRequests: []), children: [])
            return UnitProject(key: "app/app#1", team: teams[0], teams: teams, epic: epic)
        }
        let both = try Self.answer([
            Self.moved("app", "app#1", [2, 0, 0, 0, 0], at: "2026-12-07T11:30:00Z", done: [0, 0, 0, 0, 0]), Self.moved("web", "app#1", [5, 5, 0, 0, 0], at: "2026-12-07T11:50:00Z", done: [0, 0, 0, 0, 0]),
        ])
        let first = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: both)
        #expect(first.count == 1 && first[0].sinceSeconds == 1_800, "the first team's answer, once")
        let second = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([Self.moved("web", "app#1", [5, 5, 0, 0, 0], at: "2026-12-07T11:50:00Z", done: [0, 0, 0, 0, 0])], unavailable: ["app"]))
        #expect(second[0].isRead && second[0].sinceSeconds == 600, "the first team was not read: the next that was, and the project is read")
        let none = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([], unavailable: ["app", "web"]))
        #expect(!none[0].isRead && none[0].bar.byWindow == nil && !none[0].isStalled, "no team was read: nothing is known")
        let quiet = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([], unavailable: ["app"]))
        #expect(quiet[0].isRead && quiet[0].isStalled, "web was read and lists no item: it stalled")
    }

    @Test("a pick keeps the rows with tasks done in the window, or the stalled ones, and a row whose team was not read is in neither; nothing picked keeps all")
    func picks() throws {
        // The tickets say the tasks that are done (2 and 4), which the node's counts are held to.
        let projects = [
            Self.project("app", "app#1", children: (0..<2).map { Self.done("app#1-\($0)") }), Self.project("app", "app#2", children: (0..<4).map { Self.done("app#2-\($0)") }), Self.project("web", "web#1"),
        ]
        let answer = try Self.answer([
            Self.moved("app", "app#1", [2, 0, 0, 0, 0], at: "2026-12-07T11:30:00Z", done: [2, 0, 0, 0, 0]), Self.moved("app", "app#2", [0, 4, 0, 0, 0], at: "2026-12-07T10:30:00Z", done: [0, 4, 0, 0, 0]),
        ], unavailable: ["web"])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        func refs(_ pick: ProjectProgressPick?) -> [String] { rows.filter { ProjectProgressRows.isIn($0, picked: pick) }.map(\.ref) }
        #expect(refs(nil).count == 3 && refs(.window(0)) == ["app#1"] && refs(.window(1)) == ["app#2"] && refs(.window(4)).isEmpty && refs(.window(9)).isEmpty)
        #expect(refs(.stalled).isEmpty, "both moved within 3 hours, and the team that was not read has no stall")
        let sum0 = ProjectProgressRows.windowSum(of: rows, index: 0)
        let sum1 = ProjectProgressRows.windowSum(of: rows, index: 1)
        #expect(sum0.tasks == 2 && sum0.projects == 1 && sum1.tasks == 4 && sum1.projects == 1)
        #expect(ProjectProgressRows.windowSum(of: rows, index: 3) == (0, 0))
    }

    @Test("the windows are named from the ends the node gave: the first is the last hour, the others spans of hours")
    func windowNames() {
        #expect(ProjectProgressRows.windowNames([1, 3, 5, 12, 24]) == ["1 時間以内", "1〜3 時間前", "3〜5 時間前", "5〜12 時間前", "12〜24 時間前"])
        #expect(ProjectProgressRows.windowNames([2, 6]) == ["0〜2 時間前", "2〜6 時間前"], "a first window that ends at another hour is a span from now")
    }

    @Test("a span is told in the unit that reads best, with one decimal under ten", arguments: [
        (0, "0分"), (29, "0分"), (30, "1分"), (3_599, "60分"), (3_600, "1時間"), (5_400, "1.5時間"), (4_000, "1.1時間"), (35_999, "10時間"),
        (36_000, "10時間"), (171_000, "48時間"), (172_800, "2日"), (216_000, "2.5日"),
    ])
    func duration(seconds: Int, words: String) {
        #expect(ProjectProgressRows.duration(seconds: seconds) == words)
    }
}
