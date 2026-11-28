import Foundation
import Testing
@testable import AgencyAPI

@Suite("The owner's tickets answer")
struct TicketsWireTests {
    private func decode(_ json: String) throws -> OrgTicketsAnswer {
        try JSONDecoder().decode(OrgTicketsAnswer.self, from: Data(json.utf8))
    }

    /// The node's own answer with its one ticket in no epic replaced by `ticket`.
    private func withTicket(_ ticket: String) -> String {
        #"{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","teams":[{"org":"acme","team":"app","generatedAt":"2026-11-24T12:00:00Z","epics":[],"withoutEpic":["# + ticket + #"]}],"unavailable":[]}"#
    }

    @Test("the node's own answer is read as it is: epics with their children, tickets in no epic, priorities and pull requests")
    func sample() throws {
        let answer = try JSONDecoder().decode(OrgTicketsAnswer.self, from: Fixtures.data("tickets"))
        #expect(answer.org == "acme" && answer.unavailable.isEmpty)
        let team = try #require(answer.teams.first)
        #expect(team.team == "app" && team.epics.map(\.id) == ["app#10"])
        let epic = try #require(team.epics.first)
        #expect(epic.ticket.title == "Sign in with a passkey" && epic.ticket.priority == .high && epic.ticket.prioritizeWith == "app#10")
        #expect(epic.children.map(\.ref) == ["app#12", "app#13", "site#7"])
        let child = epic.children[1]
        #expect(child.status == .inProgress && child.assignee == "bob" && child.points == 5)
        #expect(child.priority == nil && child.effectivePriority == .high, "a child with no priority of its own takes its epic's")
        #expect(child.pullRequests == [OpenPullRequest(repo: "acme/app", number: 41, title: "feat(web): ask for a passkey on the sign-in page")])
        #expect(team.withoutEpic.map(\.ref) == ["app#20", "app#21"])
        #expect(team.withoutEpic[0].effectivePriority == nil && team.withoutEpic[1].priority == .deferred)
    }

    @Test("a priority or a status the app does not know is unknown, and the answer is still read")
    func unknownWords() throws {
        let answer = try decode(withTicket(#"{"ref":"app#1","title":"t","status":"parked","priority":"urgent","effectivePriority":"urgent","pullRequests":[]}"#))
        let ticket = try #require(answer.teams.first?.withoutEpic.first)
        #expect(ticket.status == .unknown && ticket.priority == .unknown && ticket.effectivePriority == .unknown)
    }

    @Test("what people wrote is shown with its hidden characters as ?: titles, the board's Team, the holder, a pull request's title, a reason")
    func shown() throws {
        let hidden = "Pay\u{202E}later"
        let ticket = #"{"ref":"app#1","title":"\#(hidden)","status":"next","team":"\#(hidden)","assignee":"\#(hidden)","pullRequests":[{"repo":"acme/app","number":7,"title":"\#(hidden)"}]}"#
        let answer = try decode(withTicket(ticket))
        let read = try #require(answer.teams.first?.withoutEpic.first)
        #expect(read.title == "Pay?later" && read.team == "Pay?later" && read.assignee == "Pay?later" && read.pullRequests[0].title == "Pay?later")
        let missing = try decode(#"{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","teams":[],"unavailable":[{"team":"site","reason":"\#(hidden)"}]}"#)
        #expect(missing.unavailable == [TicketsUnavailable(team: "site", reason: "Pay?later")])
    }

    @Test("what the node leaves out is nil, never a stand-in: no holder, no points, no priority, no target")
    func leftOut() throws {
        let answer = try decode(withTicket(#"{"ref":"app#1","title":"t","status":"backlog","pullRequests":[]}"#))
        let ticket = try #require(answer.teams.first?.withoutEpic.first)
        #expect(ticket.team == nil && ticket.assignee == nil && ticket.points == nil)
        #expect(ticket.priority == nil && ticket.effectivePriority == nil && ticket.prioritizeWith == nil)
    }

    @Test("an epic without its children is not read as one with none")
    func childrenRequired() {
        #expect(throws: DecodingError.self) {
            try decode(#"{"org":"a","generatedAt":"2026-11-24T12:00:00Z","teams":[{"org":"a","team":"app","generatedAt":"2026-11-24T12:00:00Z","epics":[{"ref":"app#1","title":"e","status":"next","pullRequests":[]}],"withoutEpic":[]}],"unavailable":[]}"#)
        }
    }
}
