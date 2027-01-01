@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The one rule the tree of units and the page of a member read a person's state by: the participant the node names, and for the viewer the one their team addresses by a name of its own
/// (`readPersons` and its tests in `web/src/entities/presence/model/usePersonStates.test.ts`).
@Suite("Which participant is a person")
struct PersonParticipantTests {
    private func snapshot(people: [(String, String)], parties: [(String, String)] = [], viewer: String? = "owner", team: String = "app") -> TeamSnapshot {
        let rows = people.map { #"{"id":"\#($0.0)","label":"\#($0.0)","kind":"human","role":"member","state":"\#($0.1)","status":"","holding":[]}"# }
        let links = parties.map { #"{"name":"\#($0.0)","id":"\#($0.1)"}"# }
        let viewerField = viewer.map { #","viewer":"\#($0)""# } ?? ""
        let json = #"{"view":{"org":"acme","team":"\#(team)","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(rows.joined(separator: ","))],"requests":[],"work":[],"epics":[]}\#(viewerField),"mine":[],"waitingOnViewer":[],"personParties":[\#(links.joined(separator: ","))],"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func state(_ person: String, _ snapshot: TeamSnapshot, viewer: String? = nil) -> String? {
        PersonParticipant.of(person, in: snapshot, viewer: viewer).map { "\($0.id)/\($0.state)" }
    }

    @Test("a person is the participant the node names as them, and a name or a label is never matched")
    func named() {
        let team = snapshot(people: [("dana-rt", "working"), ("bob", "idle")], parties: [("dana-rt", "dana")])
        #expect(state("dana", team) == "dana-rt/working")
        #expect(state("bob", team) == nil, "a participant called bob is not the person bob")
    }

    @Test("the viewer is the participant their team calls the viewer, where no entry names them")
    func viewer() {
        let team = snapshot(people: [("owner", "working")])
        #expect(state("bob", team, viewer: "bob") == "owner/working")
        #expect(state("carol", team, viewer: "bob") == nil, "only the viewer's own is read by the team's name for them")
        #expect(state("bob", team, viewer: nil) == nil, "the chart does not say who the viewer is")
        #expect(state("bob", snapshot(people: [("owner", "working"), ("bob", "working")], viewer: nil), viewer: "bob") == nil, "the team does not address the viewer, and a participant called bob is not the person")
    }

    @Test("the viewer is not that participant when an entry names it as another person, and an entry that names the viewer wins")
    func entriesWin() {
        let other = snapshot(people: [("owner", "working")], parties: [("owner", "dana")])
        #expect(state("bob", other, viewer: "bob") == nil, "the node says that participant is dana")
        #expect(state("dana", other, viewer: "bob") == "owner/working")
        let own = snapshot(people: [("bob-a", "working"), ("owner", "idle")], parties: [("bob-a", "bob")])
        #expect(state("bob", own, viewer: "bob") == "bob-a/working")
    }

    @Test("a participant the team does not list is no one's")
    func missing() {
        #expect(state("bob", snapshot(people: [], viewer: "owner"), viewer: "bob") == nil)
        #expect(state("dana", snapshot(people: [], parties: [("dana-rt", "dana")]), viewer: nil) == nil)
    }

    @Test("the persons a team may say something of are the ones the node names and the viewer, each once")
    func candidates() {
        let team = snapshot(people: [("a", "idle")], parties: [("a", "dana"), ("b", "bob")])
        #expect(Set(PersonParticipant.candidates(in: team, viewer: "bob")) == ["dana", "bob"])
        #expect(PersonParticipant.candidates(in: team, viewer: "bob").count == 2)
        #expect(Set(PersonParticipant.candidates(in: team, viewer: nil)) == ["dana", "bob"])
    }

    @Test("the tree and the page of a member say the same of a person, whoever the viewer is")
    func treeAndPageAgree() {
        let teams = [
            snapshot(people: [("owner", "working")]),
            snapshot(people: [("owner", "working")], parties: [("owner", "dana")]),
            snapshot(people: [("bob-a", "working"), ("owner", "idle")], parties: [("bob-a", "bob")]),
            snapshot(people: [("owner", "away")], viewer: nil),
            snapshot(people: [("owner", "sleeping")]),
        ]
        for team in teams {
            for viewer in [nil, "bob", "dana", "carol"] {
                let tree = UnitMembers.states(from: [team], viewer: viewer).persons["app"] ?? [:]
                let chart = OrgChartAnswer(org: "acme", label: "Acme", version: 1, viewer: viewer, units: [], members: [], shape: 2)
                for person in ["bob", "dana", "carol"] {
                    let member = ChartMember(id: person, label: person, kind: .person, unit: nil, team: "app")
                    let page = MemberPage.Reading.of(member, in: chart, teams: [team])
                    #expect(tree[person] == page.flatMap { UnitMember.State(page: $0.state) }, "\(person), viewer \(viewer ?? "none")")
                }
            }
        }
    }
}

private extension UnitMember.State {
    init?(page state: PersonStatus.State) {
        switch state {
        case .working: self = .working
        case .idle: self = .idle
        case .away: self = .away
        case .unknown: return nil
        }
    }
}
