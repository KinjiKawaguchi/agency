@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The order of the screen of all the work")
struct TicketsOrderTests {
    private func ticket(_ ref: String, status: TicketStatus = .next, priority: TicketPriority? = nil, effective: TicketPriority? = nil) -> Ticket {
        Ticket(ref: ref, title: ref, status: status, priority: priority, effectivePriority: effective)
    }

    private func placed(_ ticket: Ticket) -> Placed<Ticket> { Placed(team: "app", item: ticket) }

    @Test("groups by effective priority, Highest first, an unknown word before none, and leaves out the groups that hold nothing")
    func groups() {
        let items = [
            ticket("a", effective: .low), ticket("b"), ticket("c", effective: .highest), ticket("d", effective: .unknown),
            ticket("e", effective: .deferred), ticket("f", effective: .highest), ticket("g", effective: .high), ticket("h", effective: .medium),
        ].map(placed)
        let grouped = TicketsOrder.grouped(items) { $0.effectivePriority }
        #expect(grouped.map(\.group) == [.priority(.highest), .priority(.high), .priority(.medium), .priority(.low), .priority(.deferred), .priority(.unknown), .none])
        #expect(grouped[0].items.map(\.item.ref) == ["c", "f"], "inside a group, the order the node gave")
    }

    @Test("groups by the effective priority, never by the ticket's own, which the runtime has already applied")
    func byEffective() {
        let grouped = TicketsOrder.grouped([placed(ticket("a", priority: .low, effective: .high))]) { $0.effectivePriority }
        #expect(grouped.map(\.group) == [.priority(.high)])
    }

    @Test("Deferred and no priority are not handed out; every other group is")
    func handedOut() {
        #expect(!TicketGroup.priority(.deferred).isHandedOut && !TicketGroup.none.isHandedOut)
        #expect(TicketGroup.priority(.highest).isHandedOut && TicketGroup.priority(.low).isHandedOut)
    }

    @Test("an epic is finished only when it and every child are done, so open work is never folded away")
    func finished() {
        let epic = { (status: TicketStatus, children: [TicketStatus]) in
            TicketEpic(ticket: self.ticket("app#1", status: status), children: children.enumerated().map { self.ticket("app#\($0.offset + 2)", status: $0.element) })
        }
        #expect(TicketsOrder.isFinished(epic(.done, [.done, .done])))
        #expect(TicketsOrder.isFinished(epic(.done, [])))
        #expect(!TicketsOrder.isFinished(epic(.done, [.done, .inProgress])))
        #expect(!TicketsOrder.isFinished(epic(.inProgress, [.done])))
        let split = TicketsOrder.split([Placed(team: "app", item: epic(.done, [.done])), Placed(team: "app", item: epic(.done, [.next]))])
        #expect(split.open.count == 1 && split.finished.count == 1)
    }

    @Test("the node's own answer: its epics and tickets in no epic, how far the epic is, and where each priority comes from")
    func sample() throws {
        let answer = Fixture.decode(OrgTicketsAnswer.self, "tickets")
        #expect(TicketsOrder.epics(of: answer).map { "\($0.team):\($0.item.id)" } == ["app:app#10"])
        #expect(TicketsOrder.withoutEpic(of: answer).map(\.item.ref) == ["app#20", "app#21"])
        let epic = try #require(TicketsOrder.epics(of: answer).first?.item)
        let progress = TicketsOrder.progress(of: epic)
        #expect(progress.done == 1 && progress.total == 3)
        #expect(TicketsOrder.source(of: epic.ticket) == .own)
        #expect(TicketsOrder.source(of: epic.children[0]) == .epic)
        #expect(TicketsOrder.source(of: TicketsOrder.withoutEpic(of: answer)[0].item) == .none)
    }

    @Test("each epic and each ticket in no epic is placed with the org team that answered for it, which a priority decision goes to")
    func placedTeams() {
        let team = { (id: String, epic: String, loose: String) in
            TeamTickets(org: "acme", team: id, generatedAt: "2026-11-24T12:00:00Z", epics: [TicketEpic(ticket: self.ticket(epic), children: [])], withoutEpic: [self.ticket(loose)])
        }
        let answer = OrgTicketsAnswer(org: "acme", generatedAt: "2026-11-24T12:00:00Z", teams: [team("app", "app#1", "app#2"), team("site", "site#1", "site#2")], unavailable: [])
        #expect(TicketsOrder.epics(of: answer).map { "\($0.team):\($0.item.id)" } == ["app:app#1", "site:site#1"])
        #expect(TicketsOrder.withoutEpic(of: answer).map { "\($0.team):\($0.item.ref)" } == ["app:app#2", "site:site#2"])
    }
}
