@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The recent activity of a member (`web/src/pages/org-chart/ui/person/recent.test.ts`, `heldRefs.test.ts`, and the section of `PersonPage.tsx`): the events that are theirs by the name their team gives them,
/// newest first, within six hours, at most eight, and what the section says of a read that has not answered.
@Suite("The recent activity of a member")
struct MemberRecentTests {
    private let now = ISO8601DateFormatter().date(from: "2026-11-24T12:00:00Z")!
    private let names = ["acme/app": "lead"]

    private func instant(minutesAgo: Int) -> Instant {
        let date = now.addingTimeInterval(TimeInterval(-minutesAgo * 60))
        return try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: date))\"".utf8))
    }

    private func tag(_ id: String, _ minutesAgo: Int, team: String = "app", _ kind: ActivityEvent.Kind) -> TaggedActivity {
        TaggedActivity(org: "acme", team: team, event: ActivityEvent(id: id, at: instant(minutesAgo: minutesAgo), kind: kind))
    }

    private func message(_ id: String, _ minutesAgo: Int, from: String, to: String, team: String = "app") -> TaggedActivity {
        tag(id, minutesAgo, team: team, .message(from: from, to: to, summary: ""))
    }

    private func move(_ id: String, _ minutesAgo: Int, ref: String, team: String = "app") -> TaggedActivity {
        tag(id, minutesAgo, team: team, .statusChanged(ref: ref, title: "t", from: .next, to: .inProgress, epic: nil))
    }

    private func ids(_ events: [TaggedActivity]) -> [String] { events.map(\.event.id) }

    @Test("the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the runtime's name")
    func theirs() {
        let events = [
            message("m1", 10, from: "lead", to: "dev"), message("m2", 20, from: "dev", to: "lead"), message("m3", 30, from: "dev", to: "ops"),
            tag("a1", 40, .itemAdded(ref: "R-1", title: "t", assignee: "lead", epic: nil)), tag("a2", 41, .itemAdded(ref: "R-2", title: "t", assignee: nil, epic: nil)),
            tag("p1", 50, .prOpened(ref: "R-1", title: "t", by: "lead", issue: nil, epic: nil)), tag("p2", 51, .prMerged(ref: "R-1", title: "t", by: "dev", issue: nil, epic: nil, leadSeconds: nil)),
            tag("p3", 52, .prMerged(ref: "R-1", title: "t", by: "lead", issue: nil, epic: nil, leadSeconds: nil)),
        ]
        #expect(ids(MemberRecent.of(events, nameIn: names, refs: [], now: now)) == ["m1", "m2", "a1", "p1", "p3"])
    }

    @Test("the moves of the tasks they hold, by the refs, and no other move; from a team that gives them no name too")
    func held() {
        let events = [move("s1", 5, ref: "R-1"), move("s2", 6, ref: "R-9"), move("s3", 7, ref: "R-1", team: "site")]
        #expect(ids(MemberRecent.of(events, nameIn: names, refs: ["R-1"], now: now)) == ["s1", "s3"])
        #expect(MemberRecent.of(events, nameIn: names, refs: [], now: now).isEmpty)
    }

    @Test("newest first, not older than six hours, and at most eight")
    func newestEight() {
        let many = (0..<12).map { message("m\($0)", $0 * 10, from: "lead", to: "dev") }
        let old = message("old", 6 * 60 + 1, from: "lead", to: "dev")
        #expect(ids(MemberRecent.of([old] + many.reversed(), nameIn: names, refs: [], now: now)) == (0..<8).map { "m\($0)" })
        #expect(MemberRecent.of([old], nameIn: names, refs: [], now: now).isEmpty)
    }

    @Test("an event just inside the six hours is shown, one exactly six hours old too, and one just outside is not")
    func windowEdge() {
        #expect(ids(MemberRecent.of([message("exact", 6 * 60, from: "lead", to: "dev")], nameIn: names, refs: [], now: now)) == ["exact"])
        #expect(ids(MemberRecent.of([message("in", 6 * 60 - 1, from: "lead", to: "dev")], nameIn: names, refs: [], now: now)) == ["in"])
        #expect(MemberRecent.of([message("out", 6 * 60 + 1, from: "lead", to: "dev")], nameIn: names, refs: [], now: now).isEmpty)
    }

    @Test("events at one time keep the order they were given in")
    func ties() {
        let events = [message("first", 5, from: "lead", to: "dev"), message("second", 5, from: "lead", to: "dev")]
        #expect(ids(MemberRecent.of(events, nameIn: names, refs: [], now: now)) == ["first", "second"])
    }

    @Test("only those of the team that gives the name: the same name in another team is someone else")
    func nameIsTheTeams() {
        let events = [message("a", 1, from: "lead", to: "dev"), message("b", 2, from: "lead", to: "dev", team: "site"), tag("c", 3, team: "site", .prOpened(ref: "R-1", title: "t", by: "lead", issue: nil, epic: nil))]
        #expect(ids(MemberRecent.of(events, nameIn: names, refs: [], now: now)) == ["a"])
        #expect(MemberRecent.of(events, nameIn: [:], refs: [], now: now).isEmpty)
    }

    // MARK: the refs they hold

    private func ticket(_ ref: String, assignee: String?) -> String {
        let who = assignee.map { #","assignee":"\#($0)""# } ?? ""
        return #"{"ref":"\#(ref)","title":"t","status":"backlog","pullRequests":[]\#(who)}"#
    }

    private func tickets(team: String, epic: [String], loose: [String]) -> OrgTicketsAnswer {
        let parent = String(ticket("E-1", assignee: nil).dropLast()) + #","children":[\#(epic.joined(separator: ","))]}"#
        let json = #"{"org":"acme","team":"\#(team)","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(parent)],"withoutEpic":[\#(loose.joined(separator: ","))]}"#
        let found = try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
        return OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: [found], unavailable: [])
    }

    @Test("the refs of the tasks given the name their team uses for them, in any state, and no one else's")
    func heldRefs() {
        let answer = tickets(team: "app", epic: [ticket("C-1", assignee: "lead"), ticket("C-2", assignee: "other")], loose: [ticket("L-1", assignee: "lead"), ticket("L-2", assignee: nil)])
        #expect(MemberRecent.heldRefs(answer, names: names) == ["C-1", "L-1"])
    }

    @Test("an epic they hold is theirs too, and a team that does not name them gives none; a name is only theirs in the team that gives it")
    func heldRefsOfEpicAndTeam() {
        let json = #"{"ref":"E-9","title":"t","status":"inProgress","pullRequests":[],"assignee":"lead","children":[]}"#
        let epic = try! JSONDecoder().decode(TicketEpic.self, from: Data(json.utf8))
        let team = TeamTickets(org: "acme", team: "app", generatedAt: "2026-12-02T12:00:00Z", epics: [epic], withoutEpic: [])
        let answer = OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: [team], unavailable: [])
        #expect(MemberRecent.heldRefs(answer, names: names) == ["E-9"])
        #expect(MemberRecent.heldRefs(answer, names: [:]).isEmpty)
        #expect(MemberRecent.heldRefs(answer, names: ["acme/elsewhere": "lead"]).isEmpty)
    }

    // MARK: the teams the page reads

    private var tree: UnitTree {
        let holds = ChartHolds(people: 0, agents: 0)
        let team = ChartTeam(node: "https://node.example")
        return UnitTree(units: [ChartUnit(id: "app", label: "App", team: team, holds: holds), ChartUnit(id: "docs", label: "Docs", team: team, holds: holds)])
    }

    @Test("the teams of the unit they sit in, then the ones that name them and are not among them, each labelled by its unit")
    func teams() {
        func page(_ kind: ChartMember.Kind, unit: String?, team: String?, names: [String: String]) -> MemberPage {
            MemberPage(member: ChartMember(id: "m", label: "M", kind: kind, unit: unit, team: team), head: nil, note: "", awaited: [], isStateAwaited: false, hasReading: true, names: names)
        }
        let found = MemberRecent.teams(of: page(.agent, unit: "app", team: nil, names: ["acme/docs": "x", "acme/app": "x"]), org: "acme", tree: tree)
        #expect(found.map(\.team) == ["app", "docs"])
        #expect(found.map(\.label) == ["App", "Docs"])
        // An agent sits in its unit; a person is read in the unit of their team.
        #expect(MemberRecent.teams(of: page(.person, unit: "app", team: "docs", names: [:]), org: "acme", tree: tree).map(\.team) == ["docs"])
        #expect(MemberRecent.teams(of: page(.agent, unit: "docs", team: "app", names: [:]), org: "acme", tree: tree).map(\.team) == ["docs"])
        #expect(MemberRecent.teams(of: page(.person, unit: nil, team: nil, names: ["acme/docs": "x"]), org: "acme", tree: tree).map(\.team) == ["docs"])
        #expect(MemberRecent.teams(of: page(.person, unit: nil, team: nil, names: [:]), org: "acme", tree: tree).isEmpty)
        #expect(MemberRecent.teams(of: nil, org: "acme", tree: tree).isEmpty)
    }
}
