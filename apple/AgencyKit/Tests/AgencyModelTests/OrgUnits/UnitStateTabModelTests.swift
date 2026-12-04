@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The agents of a unit's 状態 tab: the ones under the unit and the units below it, by what they are doing, with a state said only when a team's view gave it.
@Suite("The agents of a unit's state tab")
struct UnitStateTabModelTests {
    private func member(_ id: String, _ kind: String = "agent", unit: String? = "app") -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]}"#
    }

    private func unit(_ id: String, parent: String? = nil) -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":null,"holds":{"people":0,"agents":0}}"#
    }

    private func chart(units: [String], members: [String]) -> OrgChartAnswer {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func snapshot(_ people: [(name: String, state: String, since: String?, status: String)]) -> TeamSnapshot {
        let persons = people.map {
            #"{"id":"\#($0.name)","label":"\#($0.name)","kind":"agent","role":"member","state":"\#($0.state)","since":\#($0.since.map { "\"\($0)\"" } ?? "null"),"status":"\#($0.status)","holding":[]}"#
        }
        let parties = people.map { #"{"name":"\#($0.name)","id":"\#($0.name.replacingOccurrences(of: "-rt", with: ""))"}"# }
        let json = #"{"view":{"org":"acme","team":"app","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(persons.joined(separator: ","))],"requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[],"agentParties":[\#(parties.joined(separator: ","))],"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private let since = "2026-12-02T09:30:00Z"

    @Test("a reading keeps the state, since when and the runtime's own line, and a state this app does not know is a reading with no state")
    func readings() {
        let states = UnitMembers.states(from: [snapshot([("a-rt", "working", since, "no next item"), ("b-rt", "sleeping", nil, "")])])
        #expect(states.readings["a"] == AgentReading(state: .working, since: Instant.sample(since).date, note: "no next item"))
        #expect(states.readings["b"] == AgentReading(state: nil, since: nil, note: ""), "named by a view that was read, with no state this app knows")
        #expect(states.agents["b"] == nil, "and still no dot in the tree")
    }

    @Test("an agent no view names has no reading, and the readings of two reads are one answer, the later winning")
    func mergeKeepsReadings() {
        var first = UnitMembers.states(from: [snapshot([("a-rt", "idle", nil, "")])])
        let later = UnitMembers.states(from: [snapshot([("a-rt", "working", nil, ""), ("c-rt", "away", nil, "")])])
        #expect(first.readings["z"] == nil)
        first.merge(later)
        #expect(first.readings["a"]?.state == .working && first.readings["c"]?.state == .away)
    }

    @Test("the units under a unit are the unit first and each unit before its children, a loop once, and a unit the chart does not have none")
    func unitsUnder() {
        let units = [unit("a"), unit("b", parent: "a"), unit("c", parent: "b"), unit("d", parent: "a"), unit("e")]
        let tree = UnitTree(units: chart(units: units, members: []).units)
        #expect(UnitSubtree.unitsUnder("a", in: tree) == ["a", "b", "c", "d"])
        #expect(UnitSubtree.unitsUnder("c", in: tree) == ["c"])
        #expect(UnitSubtree.unitsUnder("gone", in: tree) == [])
        let loop = UnitTree(units: chart(units: [unit("x", parent: "y"), unit("y", parent: "x")], members: []).units)
        #expect(Set(UnitSubtree.unitsUnder("x", in: loop)).count == UnitSubtree.unitsUnder("x", in: loop).count, "no unit twice")
    }

    @Test("the agents under a unit are the agents of it and of the units below, in the chart's order, and no person, no agent in no unit, no agent of another branch")
    func agentsUnder() {
        let units = [unit("a"), unit("b", parent: "a"), unit("e")]
        let list = [member("z", unit: "b"), member("y", unit: "a"), member("p", "person", unit: "a"), member("n", unit: nil), member("o", unit: "e")]
        let org = chart(units: units, members: list)
        let found = UnitSubtree.agentsUnder("a", in: org, tree: UnitTree(units: org.units))
        #expect(found.map(\.id) == ["z", "y"])
    }

    private func rows(_ ids: [String], states: MemberStates) -> [AgentRow] {
        let org = chart(units: [unit("app")], members: ids.map { member($0) })
        return UnitAgentList.rows(of: org.members, states: states)
    }

    @Test("the ones working come first, then the idle, the ones not running, a state this app does not know, and the ones no view names, each in the chart's order")
    func order() {
        let states = UnitMembers.states(from: [snapshot([
            ("w2-rt", "working", nil, ""), ("i1-rt", "idle", nil, ""), ("a1-rt", "away", nil, ""), ("u1-rt", "sleeping", nil, ""), ("w1-rt", "working", nil, ""),
        ])])
        #expect(rows(["none", "a1", "u1", "i1", "w2", "w1"], states: states).map(\.id) == ["w2", "w1", "i1", "a1", "u1", "none"])
    }

    @Test("a state is said when a view gave it, a bar while the teams are read, and unreadable after, and an unknown state is never idle")
    func lines() {
        let states = UnitMembers.states(from: [snapshot([("w-rt", "working", since, ""), ("u-rt", "sleeping", nil, "")])])
        let list = rows(["w", "u", "none"], states: states)
        #expect(UnitAgentList.line(of: list[0], isReading: false) == .state(.working, since: Instant.sample(since).date))
        #expect(UnitAgentList.line(of: list[1], isReading: true) == .unreadable, "a state this app does not know")
        #expect(UnitAgentList.line(of: list[2], isReading: true) == .reading)
        // The time is said for an agent that is working or idle and whose view gave one: not for one that is away, not running, not read, or without a time.
        let at = Date(timeIntervalSince1970: 1_795_521_600)
        #expect(UnitAgentList.shownSince(.state(.working, since: at)) == at && UnitAgentList.shownSince(.state(.idle, since: at)) == at)
        #expect(UnitAgentList.shownSince(.state(.away, since: at)) == nil, "an agent that is not running has no time")
        #expect(UnitAgentList.shownSince(.state(.working, since: nil)) == nil, "none is made up")
        #expect(UnitAgentList.shownSince(.reading) == nil && UnitAgentList.shownSince(.unreadable) == nil)
        #expect(UnitAgentList.line(of: list[2], isReading: false) == .unreadable, "no view names them, and nothing is being read")
    }
}

private extension Instant {
    /// An instant from its RFC 3339 text, as the wire decodes it.
    static func sample(_ text: String) -> Instant { try! JSONDecoder().decode(Instant.self, from: Data("\"\(text)\"".utf8)) }
}
