@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What the page of one member says (`web/src/pages/org-chart/ui/person/presence.ts` and `PersonPage.tsx`): the head's word and its time, the request that holds the member up, and when the state is a bar.
@Suite("The page of a member")
struct MemberPageTests {
    private struct Participant {
        var name: String
        var state = "working"
        var since: String?
        var waitingOnLead = false
        var waitingOnPerson: String?
        var status = ""
    }

    private func snapshot(
        team: String = "app", org: String = "acme", people: [Participant], requests: [(id: String, title: String, blocks: [String])] = [],
        waitingOnViewer: [String] = [], agents: [(String, String)] = [], persons: [(String, String)] = [], viewer: String? = "owner"
    ) -> TeamSnapshot {
        let rows = people.map { person in
            let since = person.since.map { #","since":"\#($0)""# } ?? ""
            let waiting = person.waitingOnLead ? #","waitingOn":{"kind":"lead"}"# : person.waitingOnPerson.map { #","waitingOn":{"kind":"person","person":"\#($0)"}"# } ?? ""
            return #"{"id":"\#(person.name)","label":"\#(person.name)","kind":"agent","role":"member","state":"\#(person.state)","status":"\#(person.status)","holding":[]\#(since)\#(waiting)}"#
        }
        let asks = requests.map {
            #"{"id":"\#($0.id)","kind":"question","title":"\#($0.title)","context":"","from":"lead","createdAt":"2026-12-02T11:00:00Z","blocks":[\#($0.blocks.map { "\"\($0)\"" }.joined(separator: ","))],"options":[],"answerWith":{"kind":"answer","target":"\#($0.id)"}}"#
        }
        func parties(_ name: String, _ list: [(String, String)]) -> String {
            list.isEmpty ? "" : #","\#(name)":[\#(list.map { #"{"name":"\#($0.0)","id":"\#($0.1)"}"# }.joined(separator: ","))]"#
        }
        let viewerField = viewer.map { #","viewer":"\#($0)""# } ?? ""
        let waiting = waitingOnViewer.map { "\"\($0)\"" }.joined(separator: ",")
        let json = #"{"view":{"org":"\#(org)","team":"\#(team)","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(rows.joined(separator: ","))],"requests":[\#(asks.joined(separator: ","))],"work":[],"epics":[]}\#(viewerField),"mine":[],"waitingOnViewer":[\#(waiting)]\#(parties("agentParties", agents))\#(parties("personParties", persons)),"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func chart(viewer: String? = nil, members: [ChartMember]) -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, viewer: viewer, units: [ChartUnit(id: "app", label: "App", holds: ChartHolds(people: 1, agents: 1))], members: members, shape: 2)
    }

    private let lead = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "app", team: "app")
    private let bob = ChartMember(id: "bob", label: "Bob", kind: .person, unit: "app", team: "app")

    private func page(_ member: ChartMember, _ snapshots: [TeamSnapshot], viewer: String? = nil, isReading: Bool = false) -> MemberPage {
        MemberPage.of(member, in: chart(viewer: viewer, members: [member]), snapshots: snapshots, isReadingStates: isReading)
    }

    @Test("an agent's head is the state their team gives and when it changed, with the line the runtime gives")
    func state() {
        let team = snapshot(people: [Participant(name: "lead-rt", state: "working", since: "2026-12-02T11:40:00Z", status: "Reviewing")], agents: [("lead-rt", "lead")])
        let shown = page(lead, [team])
        #expect(shown.head?.word == .working && shown.head?.since == ISO8601DateFormatter().date(from: "2026-12-02T11:40:00Z"))
        #expect(shown.note == "Reviewing" && shown.awaited.isEmpty && !shown.isStateAwaited)
    }

    @Test("a state the team does not know is no head, and never idle in its place")
    func unknownState() {
        let team = snapshot(people: [Participant(name: "lead-rt", state: "unknown")], agents: [("lead-rt", "lead")])
        #expect(page(lead, [team]).head == nil)
    }

    @Test("the viewer's turn comes before the state, with no time: they wait for the viewer's answer, and the requests that hold them are listed")
    func needsYou() {
        let team = snapshot(
            people: [Participant(name: "lead-rt", since: "2026-12-02T11:40:00Z")],
            requests: [("r-1", "Which database?", ["lead-rt"]), ("r-2", "Drop the export?", ["lead-rt"]), ("r-3", "Another", ["other"])],
            waitingOnViewer: ["lead-rt"], agents: [("lead-rt", "lead")]
        )
        let shown = page(lead, [team])
        #expect(shown.head == MemberPage.Head(word: .needsYou, since: nil))
        #expect(shown.awaited.map(\.title) == ["Which database?", "Drop the export?"])
        #expect(shown.awaited.first?.deskKey == "acme:app:r-1")
    }

    @Test("waiting on someone else comes before the state and has no time either; the viewer's turn in any team comes before it")
    func waiting() {
        let waits = snapshot(team: "app", people: [Participant(name: "lead-rt", waitingOnLead: true)], agents: [("lead-rt", "lead")])
        #expect(page(lead, [waits]).head == MemberPage.Head(word: .waiting, since: nil))
        let needs = snapshot(team: "docs", people: [Participant(name: "lead-rt2")], waitingOnViewer: ["lead-rt2"], agents: [("lead-rt2", "lead")])
        #expect(page(lead, [waits, needs]).head?.word == .needsYou)
        #expect(page(lead, [needs, waits]).head?.word == .needsYou)
    }

    @Test("a request that holds them is listed only where they wait for the viewer: waiting on someone else lists none")
    func awaitedOnlyForTheViewer() {
        let team = snapshot(
            people: [Participant(name: "lead-rt", waitingOnLead: true)], requests: [("r-1", "Which database?", ["lead-rt"])], agents: [("lead-rt", "lead")]
        )
        #expect(page(lead, [team]).awaited.isEmpty)
    }

    @Test("a team of another org says nothing, and a member no view names has no head, no note and no request")
    func otherOrgsAndUnnamed() {
        let other = snapshot(org: "beta", people: [Participant(name: "lead-rt")], waitingOnViewer: ["lead-rt"], agents: [("lead-rt", "lead")])
        let shown = page(lead, [other])
        #expect(shown.head == nil && shown.note == "" && shown.awaited.isEmpty && !shown.hasReading)
        let unlinked = snapshot(people: [Participant(name: "lead-rt")])
        #expect(page(lead, [unlinked]).head == nil, "a name or a label is never matched, only the node's join")
    }

    @Test("a person is read by the node's join of a participant to them; one the node does not name has no state")
    func person() {
        let team = snapshot(people: [Participant(name: "bob-rt", state: "idle")], persons: [("bob-rt", "bob")])
        #expect(page(bob, [team]).head?.word == .idle)
        #expect(page(ChartMember(id: "carol", label: "Carol", kind: .person, unit: "app"), [team]).head == nil)
    }

    @Test("the viewer is the participant their team calls the viewer, where no entry names the viewer by another")
    func viewer() {
        let team = snapshot(people: [Participant(name: "owner", state: "idle")], viewer: "owner")
        let owner = ChartMember(id: "alice", label: "Alice", kind: .person, unit: "app", team: "app")
        #expect(page(owner, [team], viewer: "alice").head?.word == .idle)
        #expect(page(owner, [team], viewer: "someone-else").head == nil, "only the viewer's own page reads the viewer's name")
        let named = snapshot(people: [Participant(name: "owner", state: "idle"), Participant(name: "alice-rt", state: "working")], persons: [("alice-rt", "alice")], viewer: "owner")
        #expect(page(owner, [named], viewer: "alice").head?.word == .working, "an entry that names the viewer wins")
    }

    @Test("a team that does not know a person's state never takes the place of an earlier reading, and an agent's later reading does")
    func unknownDoesNotOverride() {
        let known = snapshot(team: "app", people: [Participant(name: "bob-rt", state: "working")], persons: [("bob-rt", "bob")])
        let unknown = snapshot(team: "docs", people: [Participant(name: "bob-d", state: "unknown")], persons: [("bob-d", "bob")])
        #expect(page(bob, [known, unknown]).head?.word == .working)
        let first = snapshot(team: "app", people: [Participant(name: "a", state: "working")], agents: [("a", "lead")])
        let second = snapshot(team: "docs", people: [Participant(name: "b", state: "idle")], agents: [("b", "lead")])
        #expect(page(lead, [first, second]).head?.word == .idle)
        let lost = snapshot(team: "docs", people: [Participant(name: "b", state: "unknown")], agents: [("b", "lead")])
        #expect(page(lead, [first, lost]).head == nil, "the last team that names an agent has the word, as on the web, even when it does not know")
    }

    @Test("the state is awaited while the teams are read, for an agent, a member of a team and the viewer; never for one the node gives no state")
    func awaited() {
        #expect(page(lead, [], isReading: true).isStateAwaited)
        #expect(!page(lead, [], isReading: false).isStateAwaited)
        #expect(page(bob, [], isReading: true).isStateAwaited, "a person with a team")
        let none = ChartMember(id: "carol", label: "Carol", kind: .person, unit: "app")
        #expect(!page(none, [], isReading: true).isStateAwaited, "a person in no team who is not the viewer has none to wait for")
        #expect(page(none, [], viewer: "carol", isReading: true).isStateAwaited, "the viewer's own is given")
        let team = snapshot(people: [Participant(name: "lead-rt")], agents: [("lead-rt", "lead")])
        #expect(!page(lead, [team], isReading: true).isStateAwaited, "a reading that came is no bar")
    }

    @Test("the chart says who the reader is, and a node that does not say marks no one")
    func chartViewer() throws {
        func decode(_ viewer: String) throws -> OrgChartAnswer {
            let json = #"{"org":"acme","label":"Acme","version":1,\#(viewer)"units":[],"members":[]}"#
            return try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
        }
        #expect(try decode(#""viewer":"alice","#).viewer == "alice")
        #expect(try decode("").viewer == nil)
    }
}
