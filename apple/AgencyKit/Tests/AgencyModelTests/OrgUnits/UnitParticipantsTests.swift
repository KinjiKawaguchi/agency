@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The participants of a unit's 状態 tab: the people and agents of the unit's teams by what they are doing, what each team says of itself, and the work that cannot move
/// (`web/src/pages/org-chart/ui/tabs/state/participants.ts`).
@Suite("The participants of a unit's state tab")
struct UnitParticipantsTests {
    private struct Person {
        let id: String
        var state = "working"
        var waitingOn: String?
    }

    private struct Item {
        let ref: String
        var status = "next"
        var blockedReason: String?
        var assignee: String?
    }

    private func team(
        _ id: String, viewer: String? = "owner", people: [Person] = [], waitingOnViewer: [String] = [], work: [Item] = [], source: String = #"{"kind":"local"}"#
    ) -> Team {
        let persons = people.map { person in
            let waiting = person.waitingOn.map { #","waitingOn":{"kind":"person","person":"\#($0)"}"# } ?? ""
            return #"{"id":"\#(person.id)","label":"\#(person.id.capitalized)","kind":"agent","role":"member","state":"\#(person.state)","since":"2026-12-02T09:30:00Z"\#(waiting),"status":"","holding":[]}"#
        }
        let items = work.map { item in
            let blocked = item.blockedReason.map { #","blocked":{"reason":"\#($0)","since":"2026-12-01"}"# } ?? ""
            let assignee = item.assignee.map { #","assignee":"\#($0)""# } ?? ""
            return #"{"ref":"\#(item.ref)","title":"Title \#(item.ref)","status":"\#(item.status)"\#(blocked)\#(assignee)}"#
        }
        let viewerField = viewer.map { #""\#($0)""# } ?? "null"
        let waiting = waitingOnViewer.map { #""\#($0)""# }.joined(separator: ",")
        let json = #"""
        {"view":{"org":"acme","team":"\#(id)","label":"\#(id.capitalized)","generatedAt":"2026-12-02T12:00:00Z","people":[\#(persons.joined(separator: ","))],"requests":[],
        "work":[\#(items.joined(separator: ","))],"epics":[]},"viewer":\#(viewerField),"mine":[],"waitingOnViewer":[\#(waiting)],"source":\#(source)}
        """#
        return Team(snapshot: try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8)))
    }

    private func place(_ id: String) -> UnitTeam { UnitTeam(org: "acme", team: id, label: id.capitalized) }

    private func participants(_ reads: [String: TeamRead]) -> UnitParticipants {
        UnitParticipants.make(teams: reads.keys.sorted().map(place)) { reads[$0.team] }
    }

    @Test("the lanes are the ones with someone in them, in the order of the state: the ones who wait on the viewer first")
    func laneOrder() {
        let read = team(
            "app", people: [
                Person(id: "away-one", state: "away"), Person(id: "idle-one", state: "idle"), Person(id: "wait-one", waitingOn: "lead"), Person(id: "work-one"), Person(id: "you-one"),
            ], waitingOnViewer: ["you-one"]
        )
        let lanes = participants(["app": .ready(read)]).lanes
        #expect(lanes.map(\.presence) == [.needsYou, .working, .waiting, .idle, .away])
        #expect(lanes.map { $0.rows.map(\.person.id) } == [["you-one"], ["work-one"], ["wait-one"], ["idle-one"], ["away-one"]])
    }

    @Test("a lane nobody is in is not there, and the viewer is not listed among the participants nor counted")
    func viewerAndEmptyLanes() {
        let read = team("app", people: [Person(id: "owner"), Person(id: "a", state: "idle")])
        let result = participants(["app": .ready(read)])
        #expect(result.lanes.map(\.presence) == [.idle])
        #expect(result.lanes.flatMap(\.rows).map(\.person.id) == ["a"])
    }

    @Test("a team that answered is said as read, with where its view came from")
    func readTeam() {
        let read = team("app", people: [Person(id: "a")])
        #expect(participants(["app": .ready(read)]).teams == [.ready(place("app"), source: read.source)])
    }

    @Test("a team still read or one that failed lists nobody and is said as that, and a count is of the teams that answered only")
    func unreadTeams() {
        let failure = TeamFailure(reason: "no route", signInEnded: false)
        let result = participants(["a": .loading, "b": .failed(failure), "c": .ready(team("c", people: [Person(id: "x")]))])
        #expect(result.teams.map(\.place.team) == ["a", "b", "c"])
        #expect(result.teams[0] == .loading(place("a")))
        #expect(result.teams[1] == .failed(place("b"), failure))
        #expect(result.lanes.flatMap(\.rows).map(\.place.team) == ["c"])
        #expect(!result.isComplete)
        #expect(result.isReading, "a team still read is a bar in the lanes")
        #expect(!participants(["b": .failed(failure), "c": .ready(team("c"))]).isReading, "a team that failed is not being read")
    }

    @Test("a unit is complete once each of its teams has answered, and a team the viewer has no read of is none of theirs")
    func completeness() {
        let read = team("a", people: [Person(id: "x")])
        let all = UnitParticipants.make(teams: [place("a"), place("gone")]) { $0.team == "a" ? .ready(read) : nil }
        #expect(all.teams.count == 1, "a team with no read at all has no line")
        #expect(all.isComplete)
        #expect(!participants(["a": .ready(read), "b": .loading]).isComplete)
        #expect(UnitParticipants.make(teams: [], read: { _ in nil }).isComplete, "no team: nothing waits to be read")
    }

    @Test("blocked work is the items with a block that are not being worked on or finished, with the place they are in, in the order of the teams")
    func blocked() {
        let one = team(
            "a", work: [
                Item(ref: "a#1", blockedReason: "needsDecision"), Item(ref: "a#2", status: "inProgress", blockedReason: "external"), Item(ref: "a#3", status: "done", blockedReason: "external"),
                Item(ref: "a#4"), Item(ref: "a#5", blockedReason: "waitingOnPrevious", assignee: "backend"),
            ]
        )
        let two = team("b", work: [Item(ref: "b#1", blockedReason: "timeOrEquipment")])
        let rows = participants(["a": .ready(one), "b": .ready(two)]).blocked
        #expect(rows.map(\.item.rawRef) == ["a#1", "a#5", "b#1"])
        #expect(rows.map(\.place.team) == ["a", "a", "b"])
        #expect(rows.map(\.blocked.reason) == [.needsDecision, .waitingOnPrevious, .timeOrEquipment])
        #expect(rows[1].item.rawAssignee == "backend")
    }

    @Test("eight rows are shown and the rest fold away behind a count")
    func fold() {
        #expect(UnitParticipants.blockedShown == 8)
        #expect(UnitParticipants.hiddenBlocked(total: 8) == 0)
        #expect(UnitParticipants.hiddenBlocked(total: 9) == 1)
        #expect(UnitParticipants.hiddenBlocked(total: 0) == 0)
    }

    @Test("a participant of two teams is a row in each, told apart by the team")
    func ids() {
        let rows = participants(["a": .ready(team("a", people: [Person(id: "x")])), "b": .ready(team("b", people: [Person(id: "x")]))]).lanes.flatMap(\.rows)
        #expect(Set(rows.map(\.id)).count == 2)
    }

    // MARK: The notices above the lanes

    private static let stale = #"{"kind":"replica","fetchedAt":"2026-12-02T12:00:00Z","triedAt":"2026-12-02T12:29:00Z","error":"no route"}"#
    private static let now = ISO8601DateFormatter().date(from: "2026-12-02T12:30:00Z")!

    @Test("the teams that failed are named in one line, in the unit's order, each reason once; a team being read and one read from its own node have no notice")
    func failedNotices() throws {
        let route = TeamFailure(reason: "no route", signInEnded: false)
        let lines = participants([
            "a": .failed(route), "b": .loading, "c": .failed(TeamFailure(reason: "refused", signInEnded: false)), "d": .failed(route), "e": .ready(team("e")),
        ]).teams
        let notices = try #require(TeamNotices.of(lines, now: Self.now))
        #expect(notices.failed == ["A", "C", "D"])
        #expect(notices.causes == ["no route", "refused"])
        #expect(notices.copies.isEmpty)
    }

    @Test("a copy that could not be renewed has its own notice with the team's name; nothing to say is no notice at all")
    func copyNotices() throws {
        let copy = team("a", source: Self.stale)
        let notices = try #require(TeamNotices.of(participants(["a": .ready(copy), "b": .ready(team("b"))]).teams, now: Self.now))
        #expect(notices.failed.isEmpty && notices.causes.isEmpty)
        #expect(notices.copies == [TeamNotices.Copy(place: place("a"), notice: try #require(copy.source.staleNotice(now: Self.now)))])
        #expect(TeamNotices.of(participants(["a": .loading, "b": .ready(team("b"))]).teams, now: Self.now) == nil)
    }

    // MARK: A copy of a view

    private func notice(_ source: String) -> String? {
        let read = team("a", source: source)
        return read.source.staleNotice(now: ISO8601DateFormatter().date(from: "2026-12-02T12:30:00Z")!)
    }

    @Test("a copy says so only when it could not be renewed: with the time it was read, or that it never was; a copy that was renewed and the team's own view say nothing")
    func staleNotice() {
        #expect(notice(#"{"kind":"local"}"#) == nil)
        #expect(notice(#"{"kind":"replica","fetchedAt":"2026-12-02T12:00:00Z","triedAt":"2026-12-02T12:29:00Z"}"#) == nil, "renewed with no error")
        #expect(notice(#"{"kind":"replica","fetchedAt":"2026-12-02T12:00:00Z","triedAt":"2026-12-02T12:29:00Z","error":"no route"}"#) == Ja.Desk.staleCopy(when: "30 分前", reason: "no route"))
        #expect(notice(#"{"kind":"replica","triedAt":"2026-12-02T12:29:00Z","error":"no route"}"#) == Ja.Desk.neverRead(reason: "no route"))
        #expect(notice(#"{"kind":"newer"}"#) == nil, "a source a newer node names says nothing of its age")
    }

    @Test("a participant's state is marked as the tree marks it, and a state this app does not know has no mark")
    func marks() {
        #expect(PersonStatus.State.working.mark == .working)
        #expect(PersonStatus.State.idle.mark == .idle)
        #expect(PersonStatus.State.away.mark == .away)
        #expect(PersonStatus.State.unknown.mark == nil)
    }

    // MARK: The teams of a unit

    private func unit(_ id: String, parent: String? = nil, hasTeam: Bool = true) -> String {
        let team = hasTeam ? #"{"node":"https://n.test"}"# : "null"
        return #"{"id":"\#(id)","label":"\#(id.capitalized)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":null,"team":\#(team),"holds":{"people":0,"agents":0}}"#
    }

    private func tree(_ units: [String]) -> UnitTree {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[],"shape":2}"#
        return UnitTree(units: try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8)).units)
    }

    @Test("the teams of a unit are those of the unit and of the units under it, the unit's own first, and a unit no harness runs is no team")
    func teamsUnder() {
        let units = tree([unit("a"), unit("b", parent: "a", hasTeam: false), unit("c", parent: "b"), unit("d", parent: "a"), unit("e")])
        #expect(UnitSubtree.teamsUnder("a", org: "acme", in: units) == [place("a"), place("c"), place("d")])
        #expect(UnitSubtree.teamsUnder("b", org: "acme", in: units) == [place("c")])
        #expect(UnitSubtree.teamsUnder("gone", org: "acme", in: units) == [])
    }
}
