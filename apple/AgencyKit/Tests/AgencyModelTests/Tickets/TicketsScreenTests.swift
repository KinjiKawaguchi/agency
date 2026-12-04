@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("What the screen of all the work draws")
struct TicketsScreenTests {
    private func content(_ answer: OrgTicketsAnswer = Fixture.decode(OrgTicketsAnswer.self, "tickets")) -> TicketsScreenContent {
        TicketsScreenContent(OrgTickets(id: "acme", label: "Acme", answer: answer, readAt: Date(timeIntervalSince1970: 0)))
    }

    @Test("the node's own answer: the epic under High with how far it is, its children with where their priority comes from, and the tickets in no epic")
    func sample() throws {
        let screen = content()
        #expect(screen.missing.isEmpty && screen.finishedTitle == nil && screen.finished.isEmpty && !screen.isEmpty)
        #expect(screen.epicSections.map(\.title) == ["高"])
        let epic = try #require(screen.epicSections.first?.lines.first)
        #expect(epic.ticket.title == "Sign in with a passkey" && epic.ticket.priority == "高" && epic.progress == "3 件中 1 件完了")
        #expect(epic.children.map(\.priority) == ["高(プロジェクトから)", "高(プロジェクトから)", "低"])
        let held = epic.children[1]
        #expect(held.facts == ["進行中", "チーム App", "担当 bob", "5 ポイント"])
        #expect(held.pullRequests == ["acme/app#41 feat(web): ask for a passkey on the sign-in page"])
        #expect(screen.looseSections.map(\.title) == ["後回し", "優先度なし"])
        #expect(screen.looseSections.allSatisfy { $0.lines.allSatisfy { !$0.isHandedOut } }, "Deferred and no priority are not handed out")
        #expect(epic.ticket.isHandedOut)
    }

    /// An answer of one team with `open` made-up open tickets and `done` made-up done ones in no epic, none with a priority.
    private func answer(open: Int, done: Int = 0) -> OrgTicketsAnswer {
        let make = { (number: Int, status: String) in #"{"points":1,"pullRequests":[],"ref":"app#\#(number)","status":"\#(status)","team":"App","title":"Made-up ticket \#(number)"}"# }
        let tickets = ((0..<open).map { make($0 + 1, "next") } + (0..<done).map { make(open + $0 + 1, "done") }).joined(separator: ",")
        let json = #"{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","teams":[{"org":"acme","team":"app","generatedAt":"2026-11-24T12:00:00Z","epics":[],"withoutEpic":[\#(tickets)]}],"unavailable":[]}"#
        return try! JSONDecoder().decode(OrgTicketsAnswer.self, from: Data(json.utf8))
    }

    @Test("100 open tickets of a group are drawn open, and 101 are folded to their count")
    func foldsAboveTheLimit() throws {
        #expect(TicketsScreenContent.foldAbove == 100)
        let open = try #require(content(answer(open: 100)).looseSections.first)
        #expect(open.openLines.count == 100 && !open.isFolded)
        let folded = try #require(content(answer(open: 101)).looseSections.first)
        #expect(folded.openLines.count == 101 && folded.isFolded)
        #expect(folded.foldedTitle == "未完了(101)")
    }

    @Test("thousands of open tickets in no epic are one folded group that keeps every ticket, once and in the node's order")
    func thousandsAreFolded() throws {
        let screen = content(answer(open: 5_000))
        let section = try #require(screen.looseSections.first)
        #expect(screen.looseSections.count == 1 && section.isFolded && section.openLines.count == 5_000 && section.doneLines.isEmpty)
        #expect(section.foldedTitle == "未完了(5,000)")
        #expect(Set(section.lines.map(\.id)).count == 5_000, "none is dropped or drawn twice")
        #expect(section.lines.first?.title == "Made-up ticket 1" && section.lines.last?.title == "Made-up ticket 5000")
    }

    @Test("the done tickets of a group are apart from its open ones, folded to their count: the open stay open, in the node's order")
    func doneAreApart() throws {
        let section = try #require(content(answer(open: 25, done: 2_400)).looseSections.first)
        #expect(section.lines.count == 2_425 && section.openLines.count == 25 && section.doneLines.count == 2_400)
        #expect(!section.isFolded, "25 open tickets are drawn as they are")
        #expect(section.doneTitle == "完了(2,400)")
        #expect(section.openLines.allSatisfy { !$0.isDone } && section.doneLines.allSatisfy(\.isDone))
        #expect(section.openLines.map(\.title) == (1...25).map { "Made-up ticket \($0)" })
        #expect(section.doneLines.first?.title == "Made-up ticket 26" && section.doneLines.last?.title == "Made-up ticket 2425")
    }

    @Test("only a ticket whose status is done is done: backlog, next, in progress, release and a status the app does not know stay open")
    func onlyDoneIsDone() throws {
        let statuses = ["backlog", "next", "inProgress", "release", "done", "blocked"]
        let tickets = statuses.enumerated().map { index, status in
            #"{"points":1,"pullRequests":[],"ref":"app#\#(index + 1)","status":"\#(status)","team":"App","title":"Made-up ticket \#(index + 1)"}"#
        }.joined(separator: ",")
        let json = #"{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","teams":[{"org":"acme","team":"app","generatedAt":"2026-11-24T12:00:00Z","epics":[],"withoutEpic":[\#(tickets)]}],"unavailable":[]}"#
        let section = try #require(content(try JSONDecoder().decode(OrgTicketsAnswer.self, from: Data(json.utf8))).looseSections.first)
        #expect(section.lines.map(\.isDone) == [false, false, false, false, true, false], "each status, in the order given")
        #expect(section.doneLines.map(\.title) == ["Made-up ticket 5"])
        #expect(section.openLines.map(\.title) == ["Made-up ticket 1", "Made-up ticket 2", "Made-up ticket 3", "Made-up ticket 4", "Made-up ticket 6"])
    }

    @Test("a group with only done tickets has no open line and its fold, and one with none done has no fold of done")
    func onlyDoneOrNoneDone() throws {
        let allDone = try #require(content(answer(open: 0, done: 7)).looseSections.first)
        #expect(allDone.openLines.isEmpty && allDone.doneLines.count == 7 && !allDone.isFolded && allDone.doneTitle == "完了(7)")
        let none = try #require(content(answer(open: 7)).looseSections.first)
        #expect(none.doneLines.isEmpty && none.openLines.count == 7)
    }

    @Test("the limit counts the open tickets only: 100 open with thousands done are not folded, 101 open with them are")
    func limitCountsOpenOnly() throws {
        let hundred = try #require(content(answer(open: 100, done: 3_000)).looseSections.first)
        #expect(!hundred.isFolded && hundred.doneLines.count == 3_000)
        let more = try #require(content(answer(open: 101, done: 3_000)).looseSections.first)
        #expect(more.isFolded && more.foldedTitle == "未完了(101)" && more.doneTitle == "完了(3,000)")
    }

    @Test("what the node left out is not said: no team, no points; nobody holding it is said as such")
    func leftOut() throws {
        let screen = content()
        let loose = try #require(screen.looseSections.last?.lines.first)
        #expect(loose.facts == ["次", "チーム App", "担当なし", "1 ポイント"])
        let bare = TicketLine(org: "acme", team: "app", ticket: Ticket(ref: "app#1", title: "t", status: .backlog))
        #expect(bare.facts == ["バックログ", "担当なし"] && bare.priority == "優先度なし" && bare.pullRequests.isEmpty)
    }

    @Test("the teams that are not here come first with the node's reason, and finished epics are folded apart with how many there are")
    func missingAndFinished() throws {
        let sample = Fixture.decode(OrgTicketsAnswer.self, "tickets")
        let team = try #require(sample.teams.first)
        let epic = try #require(team.epics.first)
        let done = TicketEpic(ticket: Ticket(ref: "app#1", title: "Old", status: .done), children: epic.children.map { Ticket(ref: $0.ref, title: $0.title, status: .done) })
        let answer = OrgTicketsAnswer(
            org: "acme", generatedAt: sample.generatedAt,
            teams: [TeamTickets(org: "acme", team: "app", generatedAt: team.generatedAt, epics: [epic, done], withoutEpic: [])],
            unavailable: [TicketsUnavailable(team: "site", reason: "the team's node did not answer")]
        )
        let screen = content(answer)
        #expect(screen.missing == ["site を読めませんでした"] && !screen.missing.joined().contains("did not answer"))
        #expect(screen.epicSections.flatMap(\.lines).map(\.ticket.ref) == ["app#10"])
        #expect(screen.finishedTitle == "完了したプロジェクト(1)" && screen.finished.map(\.ticket.ref) == ["app#1"])
    }

    @Test("an org whose epics are all finished is not empty: the fold is there, and so is its count")
    func allFinished() {
        let done = TicketEpic(ticket: Ticket(ref: "app#1", title: "Old", status: .done), children: [])
        let other = TicketEpic(ticket: Ticket(ref: "app#2", title: "Older", status: .done), children: [])
        let answer = OrgTicketsAnswer(
            org: "acme", generatedAt: "2026-11-24T12:00:00Z",
            teams: [TeamTickets(org: "acme", team: "app", generatedAt: "2026-11-24T12:00:00Z", epics: [done, other], withoutEpic: [])], unavailable: []
        )
        let screen = content(answer)
        #expect(!screen.isEmpty && screen.epicSections.isEmpty && screen.finishedTitle == "完了したプロジェクト(2)")
    }

    @Test("the tickets page is in the organization tab only once the node lets the owner read it, and a choice of it falls back to the chart")
    func page() {
        #expect(OrganizationPage.pages(isTicketsAvailable: true) == [.orgChart, .tickets, .people, .overview, .results])
        #expect(OrganizationPage.pages(isTicketsAvailable: false) == [.orgChart, .people, .overview, .results])
        #expect(OrganizationPage.shown(.tickets, isTicketsAvailable: false) == .orgChart)
        #expect(OrganizationPage.shown(.tickets, isTicketsAvailable: true) == .tickets)
        #expect(OrganizationPage.shown(.people, isTicketsAvailable: false) == .people)
        #expect(OrganizationPage.shown(.overview, isTicketsAvailable: false) == .overview, "the team overview and the results are always on offer")
        #expect(OrganizationPage.shown(.results, isTicketsAvailable: true) == .results)
    }

    @Test("the tree of units is in the organization tab only once the org's chart is read in units, and a choice of it falls back to the chart")
    func unitsPage() {
        #expect(OrganizationPage.pages(isTicketsAvailable: true, hasUnits: true) == [.orgChart, .units, .tickets, .people, .overview, .results])
        #expect(OrganizationPage.pages(isTicketsAvailable: false, hasUnits: true) == [.orgChart, .units, .people, .overview, .results])
        #expect(!OrganizationPage.pages(isTicketsAvailable: true, hasUnits: false).contains(.units))
        #expect(OrganizationPage.shown(.units, isTicketsAvailable: true, hasUnits: false) == .orgChart)
        #expect(OrganizationPage.shown(.units, isTicketsAvailable: false, hasUnits: true) == .units)
        #expect(OrganizationPage.units.title == "単位")
    }

    @Test("an org read now has no notice; one read before says when and why it was not read again; one never read says why, and is not empty")
    func notices() {
        let answer = Fixture.decode(OrgTicketsAnswer.self, "tickets")
        let readAt = Date(timeIntervalSince1970: 1_795_000_000)
        #expect(content(answer).notice == nil)
        let stale = TicketsScreenContent(OrgTickets(id: "acme", label: "Acme", answer: answer, readAt: readAt, failure: "down"))
        #expect(stale.notice == Ja.Tickets.stale(readAt: JaFormat.dateTime(readAt), reason: "down"))
        #expect(stale.epicSections.map(\.title) == ["高"], "its earlier rows are drawn")
        let never = TicketsScreenContent(OrgTickets(id: "lab", label: "Lab", answer: nil, readAt: nil, failure: "down"))
        #expect(never.notice == Ja.Tickets.unreadable("down") && !never.isEmpty && never.epicSections.isEmpty)
    }

    @Test("two teams whose harnesses use the same reference keep their own rows: a row is the team's and the reference")
    func sameRefTwoTeams() {
        let ticket = Ticket(ref: "x#1", title: "t", status: .next)
        let team = { (id: String) in TeamTickets(org: "acme", team: id, generatedAt: "2026-11-24T12:00:00Z", epics: [], withoutEpic: [ticket]) }
        let answer = OrgTicketsAnswer(org: "acme", generatedAt: "2026-11-24T12:00:00Z", teams: [team("app"), team("site")], unavailable: [])
        let lines = content(answer).looseSections.flatMap(\.lines)
        #expect(lines.map(\.id) == ["app/x#1", "site/x#1"])
        #expect(Set(lines.map(\.id)).count == 2, "SwiftUI draws one row per id")
    }

    @Test("the apps say what the web says: the words are read from the web's Japanese dictionary")
    func sameWordsAsTheWeb() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let web = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/tickets.ts"), encoding: .utf8)
        func word(_ key: String) -> String? {
            guard let range = web.range(of: #"\b"# + key + #": '([^']*)'"#, options: .regularExpression) else { return nil }
            let found = String(web[range])
            return String(found.dropFirst(key.count + 3).dropLast())
        }
        let pairs: [(String, String)] = [
            ("title", Ja.Tickets.title), ("lead", Ja.Tickets.lead), ("empty", Ja.Tickets.empty), ("epics", Ja.Tickets.epics),
            ("withoutEpic", Ja.Tickets.withoutEpic), ("notHandedOut", Ja.Tickets.notHandedOut), ("noChildren", Ja.Tickets.noChildren),
            ("unheld", Ja.Tickets.unheld), ("pullRequests", Ja.Tickets.pullRequests), ("teamsMissing", Ja.Tickets.teamsMissing),
            ("highest", Ja.Tickets.priority(.highest)), ("high", Ja.Tickets.priority(.high)), ("medium", Ja.Tickets.priority(.medium)),
            ("low", Ja.Tickets.priority(.low)), ("deferred", Ja.Tickets.priority(.deferred)), ("none", Ja.Tickets.group(.none)),
            ("backlog", Ja.Tickets.status(.backlog)), ("inProgress", Ja.Tickets.status(.inProgress)), ("done", Ja.Tickets.status(.done)),
        ]
        for (key, apps) in pairs {
            #expect(word(key) == apps, "\(key): the web says \(word(key) ?? "nothing"), the apps \(apps)")
        }
    }
}
