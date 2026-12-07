@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Asking for a new task: where, and with what title")
struct NewTaskTests {
    private static func ticket(_ ref: String, title: String = "A task") -> Ticket { Ticket(ref: ref, title: title, status: .backlog) }

    private static func team(_ id: String, createWith: String? = nil, epics: [(String, String?)] = []) -> TeamTickets {
        TeamTickets(
            org: "acme", team: id, generatedAt: "2026-12-06T10:00:00Z",
            epics: epics.map { TicketEpic(ticket: ticket($0.0, title: "Epic: \($0.0) work"), children: [], createWith: $0.1) }, withoutEpic: [], createWith: createWith
        )
    }

    @Test("a team's own place comes first, then each project that gave one; a team that gave none is not offered")
    func places() {
        let teams = NewTask.teams(of: [
            Self.team("app", createWith: "app", epics: [("app#1", "app#1"), ("app#2", nil), ("app#3", "app#3")]),
            Self.team("web"), Self.team("ops", epics: [("ops#9", "ops#9")]),
        ])
        #expect(teams.map(\.team) == ["app", "ops"])
        #expect(teams[0].places == [NewTask.Place(target: "app"), NewTask.Place(target: "app#1", project: "app#1 work"), NewTask.Place(target: "app#3", project: "app#3 work")])
        #expect(teams[1].places == [NewTask.Place(target: "ops#9", project: "ops#9 work")])
    }

    @Test("a place that is no target of an envelope is not offered, and a team with only such places is not")
    func unsignablePlaces() {
        let teams = NewTask.teams(of: [Self.team("app", createWith: "owner/repo#1", epics: [("app#1", "app#1"), ("app#2", ""), ("app#3", "has space")]), Self.team("web", createWith: "a/b")])
        #expect(teams.map(\.team) == ["app"])
        #expect(teams[0].places.map(\.target) == ["app#1"])
    }

    @Test("a place is read from the wire as the runtime gave it, and its absence is absence")
    func wire() throws {
        let json = #"{"org":"acme","team":"app","generatedAt":"2026-12-06T10:00:00Z","createWith":"app","epics":[{"ref":"app#1","title":"Epic: Forms","status":"inProgress","pullRequests":[],"createWith":"app#1","children":[]},{"ref":"app#2","title":"Other","status":"backlog","pullRequests":[],"children":[]}],"withoutEpic":[]}"#
        let team = try JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
        #expect(team.createWith == "app" && team.epics.map(\.createWith) == ["app#1", nil])
        let bare = try JSONDecoder().decode(TeamTickets.self, from: Data(#"{"org":"acme","team":"app","generatedAt":"t","epics":[],"withoutEpic":[]}"#.utf8))
        #expect(bare.createWith == nil)
    }

    @Test("the teams of a unit are those that run in it and in the units under it, from the owner's read")
    func ofUnit() {
        let tree = UnitTree(units: [
            ChartUnit(id: "top", label: "Top", holds: ChartHolds(people: 0, agents: 0)),
            ChartUnit(id: "app", label: "App", parent: "top", team: ChartTeam(node: "https://node.example"), holds: ChartHolds(people: 0, agents: 0)),
            ChartUnit(id: "web", label: "Web", parent: "top", team: ChartTeam(node: "https://node.example"), holds: ChartHolds(people: 0, agents: 0)),
        ])
        let answer = OrgTicketsAnswer(org: "acme", generatedAt: "t", teams: [Self.team("app", createWith: "app"), Self.team("web", createWith: "web")], unavailable: [])
        #expect(NewTask.teams(ofUnit: "app", in: tree, answer: answer).map(\.team) == ["app"])
        #expect(NewTask.teams(ofUnit: "top", in: tree, answer: answer).map(\.team) == ["app", "web"])
        #expect(NewTask.teams(ofUnit: "missing", in: tree, answer: answer).isEmpty)
    }

    @Test("a title has a problem when it is empty, too long, or hides text; the trimmed title is what counts", arguments: [
        ("", NewTask.TitleProblem.empty), ("   ", .empty), ("\n", .empty),
        (String(repeating: "a", count: 201), .long), (String(repeating: "あ", count: 201), .long), (String(repeating: "🙂", count: 201), .long),
        ("two\nlines", .hidden), ("tab\there", .hidden), ("a\u{202E}b", .hidden), ("a\u{200B}b", .hidden),
    ])
    func problems(typed: String, expected: NewTask.TitleProblem) {
        #expect(NewTask.problem(of: typed) == expected)
    }

    @Test("a title that is fine has none, up to 200 characters once trimmed", arguments: [
        "Fix the sign-in link", "  padded  ", String(repeating: "a", count: 200), "  " + String(repeating: "a", count: 200) + "  ", String(repeating: "🙂", count: 200), "ZWJ 👨‍👩‍👧",
    ])
    func fine(typed: String) {
        #expect(NewTask.problem(of: typed) == nil)
    }

    @Test("the length is counted as the node counts it, once trimmed")
    func length() {
        #expect(NewTask.length(of: "  abc  ") == 3 && NewTask.length(of: "🙂🙂") == 2 && NewTask.length(of: "") == 0)
        #expect(NewTask.title(of: "  a b \n") == "a b")
    }

    @Test("a character with a combining mark is two for the node, which counts Unicode scalars, and not one as it looks")
    func combiningMarks() {
        let accented = "e\u{301}"
        #expect(NewTask.length(of: accented) == 2)
        #expect(NewTask.problem(of: String(repeating: accented, count: 100)) == nil, "200 scalars")
        #expect(NewTask.problem(of: String(repeating: accented, count: 101)) == .long, "202 scalars, though 101 characters to look at")
    }

    @Test("a new ticket may be given the five priorities, highest first, and none is the absence of a choice")
    func priorities() {
        #expect(NewTask.priorities == [.highest, .high, .medium, .low, .deferred])
        #expect(NewTask.titleMost == 200)
    }

    @Test("what is asked for is a createTicket decision: the place, the trimmed title, the priority with its words")
    func prepared() throws {
        let decision = PreparedDecision(newTicketAt: "app#1", title: "  Fix the link  ", priority: .high, org: "acme", team: "app")
        #expect(decision.isNewTicket && !decision.isPriority && decision.kind == nil)
        let envelope = decision.envelope(id: "1a2b3c4d5e6f708192a3b4c5d6e7f801", account: "alice", at: "2026-12-06T10:00:00Z")
        try envelope.validate()
        #expect(envelope.kind == .createTicket && envelope.target == "app#1" && envelope.text == "Fix the link" && envelope.choice == "high")
        #expect(decision.title == "Fix the link" && decision.choiceLabel == "高")
        let bare = PreparedDecision(newTicketAt: "app", title: "T", priority: nil, org: "acme", team: "app")
        #expect(bare.choice == nil && bare.choiceLabel == nil)
        let long = PreparedDecision(newTicketAt: "app", title: String(repeating: "a", count: 200), priority: nil, org: "acme", team: "app")
        #expect(long.title.unicodeScalars.count == 200 && long.text.unicodeScalars.count == 200, "the log's title is cut at 200, and a title of 200 is not cut")
    }
}
