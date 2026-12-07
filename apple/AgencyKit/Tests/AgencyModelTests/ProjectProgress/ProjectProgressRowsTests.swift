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

    private static func moved(_ team: String, _ ref: String, _ counts: [Int], at last: String) -> String {
        #"{"team":"\#(team)","project":"\#(ref)","counts":\#(counts),"lastAt":"\#(last)"}"#
    }

    @Test("the projects that moved come first, the most recent first, then the others in the list's order; a project the node does not list has zeros in every window")
    func order() throws {
        let projects = [Self.project("app", "app#1"), Self.project("app", "app#2"), Self.project("app", "app#3"), Self.project("app", "app#4")]
        let answer = try Self.answer([Self.moved("app", "app#3", [1, 0, 0, 0, 0], at: "2026-12-07T11:55:00Z"), Self.moved("app", "app#2", [0, 0, 0, 2, 0], at: "2026-12-07T05:00:00Z")])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        #expect(rows.map(\.ref) == ["app#3", "app#2", "app#1", "app#4"])
        #expect(rows[0].counts == [1, 0, 0, 0, 0] && rows[0].total == 1 && rows[0].sinceSeconds == 300)
        #expect(rows[1].total == 2 && rows[1].sinceSeconds == 7 * 3_600)
        #expect(rows[2].counts == [0, 0, 0, 0, 0] && rows[2].total == 0 && rows[2].sinceSeconds == nil)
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

    @Test("a team that could not be read has no counts, no total and no stall: it is not said to have stood still, and a project of another team is read")
    func unread() throws {
        let projects = [Self.project("app", "app#1"), Self.project("web", "web#1")]
        let answer = try Self.answer([Self.moved("web", "web#1", [3, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z")], unavailable: ["app"])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        let unreadRow = try #require(rows.first { $0.team == "app" })
        #expect(unreadRow.counts == nil && unreadRow.total == 0 && !unreadRow.isStalled && unreadRow.sinceSeconds == nil)
        #expect(rows.first { $0.team == "web" }?.counts == [3, 0, 0, 0, 0])
    }

    @Test("a project in the answer that is not in the unit's list is not drawn, and the same ref of another team is another project")
    func joinedByTeamAndRef() throws {
        let projects = [Self.project("app", "p#1")]
        let answer = try Self.answer([Self.moved("web", "p#1", [9, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z"), Self.moved("app", "gone#1", [9, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z")])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        #expect(rows.count == 1 && rows[0].total == 0)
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

    @Test("every bar is drawn against the longest, and at least 1")
    func scale() throws {
        let projects = [Self.project("app", "app#1"), Self.project("app", "app#2")]
        let rows = ProjectProgressRows.rows(of: projects, answer: try Self.answer([Self.moved("app", "app#1", [2, 3, 0, 0, 0], at: "2026-12-07T11:00:00Z"), Self.moved("app", "app#2", [1, 0, 0, 0, 0], at: "2026-12-07T11:00:00Z")]))
        #expect(ProjectProgressRows.scale(of: rows) == 5)
        #expect(ProjectProgressRows.scale(of: []) == 1)
        #expect(ProjectProgressRows.scale(of: ProjectProgressRows.rows(of: [Self.project("app", "app#1")], answer: try Self.answer([]))) == 1)
    }

    @Test("a project that two teams list is one row with the counts of the first of them that was read, and it is read when either was")
    func sharedProject() throws {
        func shared(_ teams: [String]) -> UnitProject {
            let epic = TicketEpic(ticket: Ticket(ref: "app#1", title: "Epic: Sign-in", status: .inProgress, pullRequests: []), children: [])
            return UnitProject(key: "app/app#1", team: teams[0], teams: teams, epic: epic)
        }
        let both = try Self.answer([Self.moved("app", "app#1", [2, 0, 0, 0, 0], at: "2026-12-07T11:30:00Z"), Self.moved("web", "app#1", [5, 5, 0, 0, 0], at: "2026-12-07T11:50:00Z")])
        let first = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: both)
        #expect(first.count == 1 && first[0].counts == [2, 0, 0, 0, 0] && first[0].sinceSeconds == 1_800, "the first team's counts, once")
        let second = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([Self.moved("web", "app#1", [5, 5, 0, 0, 0], at: "2026-12-07T11:50:00Z")], unavailable: ["app"]))
        #expect(second[0].counts == [5, 5, 0, 0, 0], "the first team was not read: the next that was, and the project is read")
        let none = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([], unavailable: ["app", "web"]))
        #expect(none[0].counts == nil && !none[0].isStalled, "no team was read: nothing is known")
        let quiet = ProjectProgressRows.rows(of: [shared(["app", "web"])], answer: try Self.answer([], unavailable: ["app"]))
        #expect(quiet[0].counts == [0, 0, 0, 0, 0] && quiet[0].isStalled, "web was read and lists no item: zeros, and it stalled")
    }

    @Test("a pick keeps the rows with items in the window, or the stalled ones, and a row whose team was not read is in neither; nothing picked keeps all")
    func picks() throws {
        let projects = [Self.project("app", "app#1"), Self.project("app", "app#2"), Self.project("web", "web#1")]
        let answer = try Self.answer([Self.moved("app", "app#1", [2, 0, 0, 0, 0], at: "2026-12-07T11:30:00Z"), Self.moved("app", "app#2", [0, 4, 0, 0, 0], at: "2026-12-07T10:30:00Z")], unavailable: ["web"])
        let rows = ProjectProgressRows.rows(of: projects, answer: answer)
        func refs(_ pick: ProjectProgressPick?) -> [String] { rows.filter { ProjectProgressRows.isIn($0, picked: pick) }.map(\.ref) }
        #expect(refs(nil).count == 3 && refs(.window(0)) == ["app#1"] && refs(.window(1)) == ["app#2"] && refs(.window(4)).isEmpty && refs(.window(9)).isEmpty)
        #expect(refs(.stalled).isEmpty, "both moved within 3 hours, and the team that was not read has no stall")
        let sum0 = ProjectProgressRows.windowSum(of: rows, index: 0)
        let sum1 = ProjectProgressRows.windowSum(of: rows, index: 1)
        #expect(sum0.items == 2 && sum0.projects == 1 && sum1.items == 4 && sum1.projects == 1)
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
