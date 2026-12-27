@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The tasks a member holds (`web/src/pages/org-chart/ui/person/heldBy.ts`): theirs by the name their team gives them, listed by project and state, with the backlog counted and the teams that are not known named.
@Suite("The tasks a member holds")
struct HeldTasksTests {
    private func ticket(_ ref: String, _ status: String, assignee: String?) -> String {
        let who = assignee.map { #","assignee":"\#($0)""# } ?? ""
        return #"{"ref":"\#(ref)","title":"\#(ref.lowercased())","status":"\#(status)","pullRequests":[]\#(who)}"#
    }

    private func epic(_ ref: String, children: [String]) -> String {
        String(ticket(ref, "inProgress", assignee: nil).dropLast()) + #","children":[\#(children.joined(separator: ","))]}"#
    }

    private func team(_ id: String, epics: [String] = [], loose: [String] = []) -> TeamTickets {
        let json = #"{"org":"acme","team":"\#(id)","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epics.joined(separator: ","))],"withoutEpic":[\#(loose.joined(separator: ","))]}"#
        return try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
    }

    private func answer(_ teams: [TeamTickets]) -> OrgTicketsAnswer { OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: teams, unavailable: []) }

    private let names = ["acme/app": "lead-rt"]

    @Test("a ticket is theirs when its assignee is the name its own team gives them, never by a label: the same name in another team's board is not theirs")
    func byName() {
        let held = HeldTasks.of(
            answer([team("app", loose: [ticket("A-1", "inProgress", assignee: "lead-rt"), ticket("A-2", "inProgress", assignee: "other")]), team("docs", loose: [ticket("D-1", "inProgress", assignee: "lead-rt")])]),
            names: names
        )
        #expect(held.groups.flatMap(\.tasks).map(\.key) == ["app/A-1"])
    }

    @Test("a ticket with no assignee is no one's, also in a team that has no name for the member")
    func unassigned() {
        let held = HeldTasks.of(answer([team("app", loose: [ticket("A-1", "inProgress", assignee: nil)]), team("docs", loose: [ticket("D-1", "inProgress", assignee: nil)])]), names: names)
        #expect(held.groups.isEmpty && held.backlog.isEmpty)
    }

    @Test("only the states in progress, release and next are listed, in that order; the backlog is counted by team and done is neither")
    func states() {
        let held = HeldTasks.of(
            answer([team("app", loose: [
                ticket("A-1", "next", assignee: "lead-rt"), ticket("A-2", "backlog", assignee: "lead-rt"), ticket("A-3", "inProgress", assignee: "lead-rt"),
                ticket("A-4", "done", assignee: "lead-rt"), ticket("A-5", "release", assignee: "lead-rt"), ticket("A-6", "backlog", assignee: "lead-rt"),
            ])]),
            names: names
        )
        #expect(held.groups.flatMap(\.tasks).map(\.key) == ["app/A-3", "app/A-5", "app/A-1"])
        #expect(held.count == 3)
        #expect(held.backlog == [HeldTasks.Backlog(team: "app", name: "lead-rt", count: 2)])
    }

    @Test("projects come first in the order the nodes gave them, and the tasks in no project last")
    func projects() {
        let held = HeldTasks.of(
            answer([team("app", epics: [epic("E-1", children: [ticket("A-1", "next", assignee: "lead-rt")]), epic("E-2", children: [ticket("A-2", "next", assignee: "lead-rt")])], loose: [ticket("A-3", "next", assignee: "lead-rt")])]),
            names: names
        )
        #expect(held.groups.map { $0.project?.key } == ["app/E-1", "app/E-2", nil])
    }

    @Test("a team the member is named in that the answer lacks is unread, and a team that names them nothing counts no task; no backlog line for a team with none")
    func unread() {
        let held = HeldTasks.of(answer([team("app"), team("docs", loose: [ticket("D-1", "inProgress", assignee: "x")])]), names: ["acme/app": "lead-rt", "acme/site": "lead-s", "other/app": "lead-o"])
        #expect(held.unread == ["site"], "the teams of other orgs are not this answer's")
        #expect(held.groups.isEmpty && held.backlog.isEmpty)
    }

    @Test("a member with no name in any team holds nothing, which is not the same as the teams not saying")
    func unnamed() {
        let held = HeldTasks.of(answer([team("app", loose: [ticket("A-1", "inProgress", assignee: "lead-rt")])]), names: [:])
        #expect(held.groups.isEmpty && held.unread.isEmpty)
    }

    // MARK: How the teams name them

    private let member = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "app", team: "app")

    private func page(names: [String: String]) -> MemberPage {
        MemberPage(member: member, head: nil, note: "", awaited: [], isStateAwaited: false, hasReading: !names.isEmpty, names: names)
    }

    private func read(_ id: String, _ read: TeamReadState.Read) -> TeamReadState {
        TeamReadState(team: try! JSONDecoder().decode(TeamRef.self, from: Data(#"{"id":"\#(id)","label":"\#(id.capitalized)","location":"local"}"#.utf8)), read: read)
    }

    @Test("the names are not known while a team has not answered; after it, the names and the labels of the teams that could not be read")
    func identity() {
        #expect(MemberNames.of(page(names: names), reads: [read("app", .failed), read("docs", .loading)]) == .loading)
        #expect(MemberNames.of(page(names: names), reads: [read("app", .failed)]) == .known(names: names, unread: ["App"]))
        #expect(MemberNames.of(page(names: [:]), reads: []) == .known(names: [:], unread: []))
    }

    // MARK: The section

    private func chart() -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, units: [ChartUnit(id: "site", label: "Site", holds: ChartHolds(people: 0, agents: 0))], members: [])
    }

    private func section(
        _ member: ChartMember? = nil, names: [String: String]? = nil, known: MemberNames? = nil, access: TabAccess = .available, answer: OrgTicketsAnswer? = nil, failure: String? = nil
    ) -> HeldSection {
        let subject = member ?? self.member
        let held = page(names: names ?? self.names)
        let aPage = MemberPage(member: subject, head: nil, note: "", awaited: [], isStateAwaited: false, hasReading: held.hasReading, names: held.names)
        return HeldSection.of(aPage, chart: chart(), names: known ?? .known(names: aPage.names, unread: []), access: access, answer: answer, failure: failure)
    }

    @Test("there is no section where the tickets are not the viewer's, nor for a person in no team that no team names; the words stay while access is read")
    func hidden() {
        #expect(section(access: .none) == .hidden)
        #expect(section(ChartMember(id: "bob", label: "Bob", kind: .person, unit: "app"), names: [:]) == .hidden)
        #expect(section(access: .loading) == .awaited)
        #expect(section(known: .loading, answer: answer([team("app")])) == .awaited)
        #expect(section(access: .loading, answer: answer([team("app")])) == .awaited, "the section waits for the access, whatever answer is at hand")
    }

    @Test("an agent no team names says so, unless a team could not be read, which is named instead; a person's sentence is their own")
    func unnamedSection() {
        #expect(section(names: [:], known: .known(names: [:], unread: [])) == .unnamed(isAgent: true, unread: []))
        #expect(section(names: [:], known: .known(names: [:], unread: ["Docs"])) == .unnamed(isAgent: true, unread: ["Docs"]))
        let person = ChartMember(id: "bob", label: "Bob", kind: .person, unit: "app", team: "app")
        #expect(section(person, names: [:], known: .known(names: [:], unread: [])) == .unnamed(isAgent: false, unread: []))
    }

    @Test("tickets that could not be read are the section's failure, and while no answer or failure has come the tasks are a bar")
    func readFailure() {
        #expect(section(failure: "HTTP 502") == .failed("HTTP 502"))
        #expect(section() == .awaited)
    }

    @Test("a team the tickets lack and a team whose view failed are each named once, by the unit's label where the chart has one")
    func namedOnce() {
        let held = section(names: ["acme/app": "lead-rt", "acme/site": "lead-s"], known: .known(names: ["acme/app": "lead-rt", "acme/site": "lead-s"], unread: ["Site", "Docs"]), answer: answer([team("app")]))
        guard case .known(_, let unread) = held else { Issue.record("should be known"); return }
        #expect(unread == ["Site", "Docs"])
    }
}
