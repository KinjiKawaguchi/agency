@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The people and agents under a unit of the tree: the lead first, each agent with the state its team's view gives, and a talk bubble only where the node lists a
/// conversation. A state the node did not give is never drawn as idle.
@Suite("The people and agents under a unit")
struct UnitMembersTests {
    private func member(_ id: String, _ kind: String, unit: String? = "app") -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]}"#
    }

    private func chart(members: [String], head: String? = "lead") -> OrgChartAnswer {
        let unit = #"{"id":"app","label":"App","parent":null,"head":\#(head.map { "\"\($0)\"" } ?? "null"),"holds":{"people":1,"agents":3}}"#
        let json = #"{"org":"acme","label":"Acme","version":1,"head":"alice","units":[\#(unit)],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func snapshot(people: [(name: String, state: String)], parties: [(name: String, id: String)]?) -> TeamSnapshot {
        let persons = people.map { #"{"id":"\#($0.name)","label":"\#($0.name)","kind":"agent","role":"member","state":"\#($0.state)","status":"","holding":[]}"# }
        let partiesField = parties.map { #","agentParties":[\#($0.map { #"{"name":"\#($0.name)","id":"\#($0.id)"}"# }.joined(separator: ","))]"# } ?? ""
        let json = #"{"view":{"org":"acme","team":"app","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(persons.joined(separator: ","))],"requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[]\#(partiesField),"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func talkable(orgAgent: String) -> TalkableAgent {
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(orgAgent)-rt","label":"\#(orgAgent)","orgAgent":"\#(orgAgent)","isAwaitingReply":false,"takesCustody":["hardware"]}"#
        return try! JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    private let people = [("lead-rt", "working"), ("swe-rt", "idle"), ("qa-rt", "away"), ("new-rt", "sleeping")]
    private let parties = [("lead-rt", "lead"), ("swe-rt", "swe"), ("qa-rt", "qa"), ("new-rt", "new")]

    private func members(
        _ members: [String], head: String? = "lead", snapshot: TeamSnapshot?, talk: Set<String> = []
    ) -> [UnitMember] {
        let chart = chart(members: members, head: head)
        return UnitMembers.members(of: chart.units[0], in: chart, snapshot: snapshot, talkAgent: { talk.contains($0) ? talkable(orgAgent: $0) : nil })
    }

    @Test("the lead is first, then the others in the order the chart gave, and only the ones the org puts in the unit")
    func order() {
        let list = members([member("swe", "agent"), member("lead", "agent"), member("qa", "agent"), member("far", "agent", unit: "other"), member("none", "agent", unit: nil)], snapshot: nil)
        #expect(list.map(\.id) == ["lead", "swe", "qa"])
        #expect(list.map(\.isLead) == [true, false, false])
    }

    @Test("a unit that names no head has no lead, and keeps the order")
    func noHead() {
        let list = members([member("swe", "agent"), member("lead", "agent")], head: nil, snapshot: nil)
        #expect(list.map(\.id) == ["swe", "lead"] && !list.contains { $0.isLead })
    }

    @Test("an agent's state is the one its team's view gives for the participant the node names as the agent")
    func states() {
        let view = snapshot(people: people.map { ($0.0, $0.1) }, parties: parties.map { ($0.0, $0.1) })
        let list = members([member("lead", "agent"), member("swe", "agent"), member("qa", "agent")], snapshot: view)
        #expect(list.map(\.state) == [.working, .idle, .away])
    }

    @Test("no state is drawn where the node did not give one: no view, no link to a participant, a state this app does not know, or a person")
    func neverIdle() {
        let linked = snapshot(people: people.map { ($0.0, $0.1) }, parties: parties.map { ($0.0, $0.1) })
        #expect(members([member("lead", "agent")], snapshot: nil).map(\.state) == [nil], "no view was read")
        #expect(members([member("lead", "agent")], snapshot: snapshot(people: people.map { ($0.0, $0.1) }, parties: nil)).map(\.state) == [nil], "the node links no participant")
        #expect(members([member("lead", "agent")], snapshot: snapshot(people: people.map { ($0.0, $0.1) }, parties: [("swe-rt", "swe")])).map(\.state) == [nil], "linked to no one")
        #expect(members([member("new", "agent")], head: nil, snapshot: linked).map(\.state) == [nil], "a state this app does not know")
        #expect(members([member("alice", "person")], head: nil, snapshot: linked).map(\.state) == [nil], "the node gives a person no link")
        let wronglyLinked = snapshot(people: [("alice-rt", "working")], parties: [("alice-rt", "alice")])
        #expect(members([member("alice", "person")], head: nil, snapshot: wronglyLinked).map(\.state) == [nil], "a person is never given an agent's state, whatever the link says")
        #expect(members([member("ghost", "agent")], head: nil, snapshot: snapshot(people: [], parties: [("ghost-rt", "ghost")])).map(\.state) == [nil], "named, and not in the view")
    }

    @Test("a talk bubble is for an agent the node lists a conversation with, and for no person")
    func talk() {
        let list = members([member("lead", "agent"), member("swe", "agent"), member("alice", "person")], snapshot: nil, talk: ["lead", "alice"])
        #expect(list.map { $0.talk?.orgAgent } == ["lead", nil, nil], "swe has no conversation, and a person has none whatever the list says")
    }
}
