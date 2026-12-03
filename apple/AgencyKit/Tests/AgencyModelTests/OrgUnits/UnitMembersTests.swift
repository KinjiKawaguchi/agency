@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The people and agents under a unit of the tree: the lead first, each agent with the state its team's view gives, and a talk bubble only where the node lists a
/// conversation. A state the node did not give is never drawn as idle.
@Suite("The people and agents under a unit")
struct UnitMembersTests {
    private func member(_ id: String, _ kind: String, unit: String? = "app", team: String? = nil) -> String {
        let teamField = team.map { #","team":"\#($0)""# } ?? ""
        return #"{"id":"\#(id)","label":"\#(id.capitalized)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]\#(teamField)}"#
    }

    private func chart(members: [String], head: String? = "lead") -> OrgChartAnswer {
        let unit = #"{"id":"app","label":"App","parent":null,"head":\#(head.map { "\"\($0)\"" } ?? "null"),"holds":{"people":1,"agents":3}}"#
        let json = #"{"org":"acme","label":"Acme","version":1,"head":"alice","units":[\#(unit)],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func snapshot(
        people: [(name: String, state: String)], parties: [(name: String, id: String)]?, personParties: [(name: String, id: String)]? = nil, team: String = "app"
    ) -> TeamSnapshot {
        let persons = people.map { #"{"id":"\#($0.name)","label":"\#($0.name)","kind":"agent","role":"member","state":"\#($0.state)","status":"","holding":[]}"# }
        func field(_ name: String, _ list: [(name: String, id: String)]?) -> String {
            list.map { #","\#(name)":[\#($0.map { #"{"name":"\#($0.name)","id":"\#($0.id)"}"# }.joined(separator: ","))]"# } ?? ""
        }
        let partiesField = field("agentParties", parties) + field("personParties", personParties)
        let json = #"{"view":{"org":"acme","team":"\#(team)","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(persons.joined(separator: ","))],"requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[]\#(partiesField),"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func talkable(orgAgent: String) -> TalkableAgent {
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(orgAgent)-rt","label":"\#(orgAgent)","orgAgent":"\#(orgAgent)","isAwaitingReply":false,"takesCustody":["hardware"]}"#
        return try! JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    private let people = [("lead-rt", "working"), ("swe-rt", "idle"), ("qa-rt", "away"), ("new-rt", "sleeping")]
    private let parties = [("lead-rt", "lead"), ("swe-rt", "swe"), ("qa-rt", "qa"), ("new-rt", "new")]

    private func unit(_ id: String, parent: String? = nil, head: String? = nil) -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":\#(head.map { "\"\($0)\"" } ?? "null"),"holds":{"people":1,"agents":3}}"#
    }

    private func orgChart(units: [String], members: [String], head: String? = nil) -> OrgChartAnswer {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":\#(head.map { "\"\($0)\"" } ?? "null"),"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func members(
        _ members: [String], head: String? = "lead", states: MemberStates = MemberStates(), talk: Set<String> = []
    ) -> [UnitMember] {
        let chart = chart(members: members, head: head)
        return UnitMembers.members(of: chart.units[0], in: chart, states: states, talkAgent: { talk.contains($0) ? talkable(orgAgent: $0) : nil })
    }

    private var linkedStates: MemberStates {
        UnitMembers.states(from: [snapshot(people: people.map { ($0.0, $0.1) }, parties: parties.map { ($0.0, $0.1) })])
    }

    @Test("the members of every place at once are the members of each place asked for alone, for a unit, a member heading two places, and the org itself")
    func allAtOnce() {
        let units = [unit("app", head: "lead"), unit("site", head: "ann"), unit("empty")]
        let list = [
            member("lead", "agent", unit: "app"), member("swe", "agent", unit: "site"), member("ann", "person", unit: "app", team: "app"),
            member("qa", "agent", unit: nil), member("far", "agent", unit: "gone"),
        ]
        let chart = orgChart(units: units, members: list, head: "qa")
        let states = linkedStates
        let talk: (String) -> TalkableAgent? = { $0 == "swe" ? talkable(orgAgent: $0) : nil }
        let all = UnitMembers.all(in: chart, states: states, talkAgent: talk)
        for unit in chart.units { #expect(all[unit.id] == UnitMembers.members(of: unit, in: chart, states: states, talkAgent: talk), "\(unit.id)") }
        #expect(all[UnitMembers.orgPlace] == UnitMembers.members(ofOrgIn: chart, states: states, talkAgent: talk))
        #expect(all["app"]?.map(\.member.id) == ["lead", "ann"] && all["site"]?.map(\.member.id) == ["ann", "swe"], "a head sitting in another place is drawn first, as a copy")
        #expect(all["empty"] == [] && all["gone"] == nil, "a place the chart has no unit for has no entry")
    }

    @Test("the lead is first, then the others in the order the chart gave, and only the ones the org puts in the unit")
    func order() {
        let list = members([member("swe", "agent"), member("lead", "agent"), member("qa", "agent"), member("far", "agent", unit: "other"), member("none", "agent", unit: nil)])
        #expect(list.map(\.member.id) == ["lead", "swe", "qa"])
        #expect(list.map(\.isLead) == [true, false, false] && list.map(\.isCopy) == [false, false, false])
    }

    @Test("a unit that names no head has no lead, and keeps the order")
    func noHead() {
        let list = members([member("swe", "agent"), member("lead", "agent")], head: nil)
        #expect(list.map(\.member.id) == ["swe", "lead"] && !list.contains { $0.isLead })
    }

    @Test("a person who sits in one unit and heads another is first in the one they head, a copy that says where they sit, and still listed where they sit")
    func headOfAnotherUnit() {
        let chart = orgChart(
            units: [unit("a", head: "lead-a"), unit("b", head: "boss")],
            members: [member("lead-a", "agent", unit: "a"), member("boss", "person", unit: "a"), member("bee", "agent", unit: "b"), member("cee", "agent", unit: "b")]
        )
        let b = UnitMembers.members(of: chart.units[1], in: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(b.map(\.member.id) == ["boss", "bee", "cee"], "the head of b first, though they sit in a")
        #expect(b[0].isLead && b[0].isCopy && b[0].sitsIn?.id == "a", "a copy, tagged with the unit they sit in")
        #expect(!b[1].isCopy && b[1].sitsIn == nil && !b[1].isLead)
        let a = UnitMembers.members(of: chart.units[0], in: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(a.map(\.member.id) == ["lead-a", "boss"], "and still listed in a, where they sit, not as a copy")
        #expect(!a[1].isCopy && a[1].sitsIn == nil && !a[1].isLead)
        #expect(a[1].id != b[0].id, "drawn twice, so the place is part of the identity")
    }

    @Test("a head the org put in no unit is drawn in the unit they head, as a copy with no unit to say")
    func headWithNoUnit() {
        let chart = orgChart(units: [unit("a", head: "boss")], members: [member("boss", "person", unit: nil), member("bee", "agent", unit: "a")])
        let list = UnitMembers.members(of: chart.units[0], in: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(list.map(\.member.id) == ["boss", "bee"])
        #expect(list[0].isCopy && list[0].sitsIn == nil && list[0].isLead)
    }

    @Test("the org's own place has its head first and then the members in no unit; a unit's member is not there")
    func orgPlace() {
        let chart = orgChart(
            units: [unit("a", head: "lead-a")], members: [member("zed", "person", unit: nil), member("ceo", "person", unit: "a"), member("lead-a", "agent", unit: "a"), member("ann", "person", unit: nil)],
            head: "ceo"
        )
        let list = UnitMembers.members(ofOrgIn: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(list.map(\.member.id) == ["ceo", "zed", "ann"])
        #expect(list[0].isLead && list[0].isCopy && list[0].sitsIn?.id == "a")
        #expect(!list[1].isCopy && list[1].sitsIn == nil)
    }

    @Test("a unit that is called org keeps its own members, and the members in no unit stay in the org's place")
    func unitNamedOrg() {
        let chart = orgChart(units: [unit("org", head: "lead-o")], members: [member("lead-o", "agent", unit: "org"), member("bee", "agent", unit: "org"), member("loose", "person", unit: nil)])
        let inUnit = UnitMembers.members(of: chart.units[0], in: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(inUnit.map(\.member.id) == ["lead-o", "bee"], "the member of no unit is not in the unit called org")
        let ofOrg = UnitMembers.members(ofOrgIn: chart, states: MemberStates(), talkAgent: { _ in nil })
        #expect(ofOrg.map(\.member.id) == ["loose"], "and the unit's members are not in the org's place")
        #expect(Set(inUnit.map(\.id)).isDisjoint(with: Set(ofOrg.map(\.id))))
    }

    @Test("an agent's state is the one its team's view gives for the participant the node names as the agent")
    func agentStates() {
        let list = members([member("lead", "agent"), member("swe", "agent"), member("qa", "agent")], states: linkedStates)
        #expect(list.map(\.state) == [.working, .idle, .away])
    }

    @Test("the states of every team are one answer, so a head drawn in a unit they do not sit in still has theirs")
    func statesOfAllTeams() {
        let other = snapshot(people: [("boss-rt", "idle")], parties: [("boss-rt", "boss")])
        let states = UnitMembers.states(from: [snapshot(people: people.map { ($0.0, $0.1) }, parties: parties.map { ($0.0, $0.1) }), other])
        #expect(states.agents["lead"] == .working && states.agents["boss"] == .idle && states.agents.count == 4 && states.agents["new"] == nil, "an unknown state has no entry")
    }

    @Test("no state is drawn where the node did not give one: no view, no link to a participant, a state this app does not know, or a person")
    func neverIdle() {
        #expect(members([member("lead", "agent")]).map(\.state) == [nil], "no view was read")
        #expect(UnitMembers.states(from: [snapshot(people: people.map { ($0.0, $0.1) }, parties: nil)]) == MemberStates(), "the node links no participant")
        #expect(members([member("lead", "agent")], states: UnitMembers.states(from: [snapshot(people: people.map { ($0.0, $0.1) }, parties: [("swe-rt", "swe")])])).map(\.state) == [nil], "linked to no one")
        #expect(members([member("new", "agent")], head: nil, states: linkedStates).map(\.state) == [nil], "a state this app does not know")
        #expect(members([member("alice", "person", team: "app")], head: nil, states: linkedStates).map(\.state) == [nil], "the node gave this person no link")
        let wronglyLinked = UnitMembers.states(from: [snapshot(people: [("alice-rt", "working")], parties: [("alice-rt", "alice")])])
        #expect(members([member("alice", "person", team: "app")], head: nil, states: wronglyLinked).map(\.state) == [nil], "a person is never given an agent's state, whatever the link says")
        #expect(UnitMembers.states(from: [snapshot(people: [], parties: [("ghost-rt", "ghost")])]) == MemberStates(), "named, and not in the view")
    }

    private func personStates(_ participants: [(String, String)], links: [(String, String)], team: String = "app") -> MemberStates {
        UnitMembers.states(from: [snapshot(people: participants.map { ($0.0, $0.1) }, parties: nil, personParties: links.map { ($0.0, $0.1) }, team: team)])
    }

    @Test("a person's state is the one their team's view gives for the participant the node names as the person, read from the team the node says")
    func personsGetTheirState() {
        let states = personStates([("bob-rt", "working"), ("ann-rt", "away")], links: [("bob-rt", "bob"), ("ann-rt", "ann")])
        let list = members([member("bob", "person", team: "app"), member("ann", "person", team: "app")], head: nil, states: states)
        #expect(list.map(\.state) == [.working, .away])
    }

    @Test("a person has no state without a team, from the view of another team, or by a name that is not linked")
    func personNeverIdle() {
        let states = personStates([("bob-rt", "working"), ("bob", "idle")], links: [("bob-rt", "bob")])
        #expect(members([member("bob", "person", team: nil)], head: nil, states: states).map(\.state) == [nil], "the node names no team for them: unknown, never idle")
        #expect(members([member("bob", "person", team: "other")], head: nil, states: states).map(\.state) == [nil], "their team's view is not the one that names them")
        #expect(members([member("carl", "person", team: "app")], head: nil, states: personStates([("carl", "idle")], links: [])).map(\.state) == [nil], "a participant called carl is not the person carl: the join is by the node's link")
        #expect(members([member("bob", "person", team: "app")], head: nil, states: personStates([("bob-rt", "sleeping")], links: [("bob-rt", "bob")])).map(\.state) == [nil], "a state this app does not know")
        #expect(personStates([("bob-rt", "working")], links: [("bob-rt", "bob")]).persons["app"]?["bob"] == .working)
    }

    @Test("an agent is given no state by a person's link, whatever team it names")
    func agentIsNotAPerson() {
        let states = personStates([("lead-rt", "working")], links: [("lead-rt", "lead")])
        #expect(members([member("lead", "agent", team: "app")], states: states).map(\.state) == [nil], "the node linked this participant as a person, not as the agent")
    }

    @Test("an agent's state does not need a team, and the person of one team and the agent of another do not meet")
    func agentsAndPersons() {
        let both = UnitMembers.states(from: [
            snapshot(people: [("lead-rt", "working")], parties: [("lead-rt", "lead")], personParties: nil, team: "app"),
            snapshot(people: [("bob-rt", "idle")], parties: nil, personParties: [("bob-rt", "bob")], team: "docs"),
        ])
        #expect(both.agents == ["lead": .working] && both.persons == ["docs": ["bob": .idle]])
    }

    @Test("a talk bubble is for an agent the node lists a conversation with, and for no person")
    func talk() {
        let list = members([member("lead", "agent"), member("swe", "agent"), member("alice", "person")], talk: ["lead", "alice"])
        #expect(list.map { $0.talk?.orgAgent } == ["lead", nil, nil], "swe has no conversation, and a person has none whatever the list says")
    }
}
