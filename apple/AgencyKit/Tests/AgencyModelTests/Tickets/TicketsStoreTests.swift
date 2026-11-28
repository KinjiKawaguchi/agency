@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeTicketsSource: TicketsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities: [String] = ["tickets"]
    private var _tickets: Result<OrgTicketsAnswer, Error> = .success(Fixture.decode(OrgTicketsAnswer.self, "tickets"))
    private var _asked = 0

    var asked: Int { lock.withLock { _asked } }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    func set(tickets: Result<OrgTicketsAnswer, Error>) { lock.withLock { _tickets = tickets } }

    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        try lock.withLock {
            _asked += 1
            return try _tickets.get()
        }
    }
}

@MainActor
@Suite("The owner's screen of all the work")
struct TicketsStoreTests {
    private let source = FakeTicketsSource()
    private func store() -> TicketsStore { TicketsStore(source: source, retry: .never) }

    @Test("the owner of a node that lists the capability has the screen, with the node's answer in the order work is handed out")
    func available() async throws {
        let store = store()
        await store.refresh()
        #expect(store.isAvailable && store.hasAnswered && store.loading == .loaded)
        let org = try #require(store.orgs.first)
        #expect(org.id == "acme")
        #expect(org.openEpics.map(\.group) == [.priority(.high)])
        #expect(org.finishedEpics.isEmpty)
        #expect(org.withoutEpic.map(\.group) == [.priority(.deferred), .none])
    }

    @Test("a node that does not list the capability is not asked, and there is no screen")
    func noCapability() async {
        source.set(capabilities: ["history"])
        let store = store()
        await store.refresh()
        #expect(!store.isAvailable && store.orgs.isEmpty && store.loading == .loaded)
        #expect(source.asked == 0)
    }

    @Test("a refusal (anyone but the owner, or an org that is not theirs) is no screen and no word of it")
    func refused() async {
        for status in [403, 404] {
            source.set(tickets: .failure(NodeError.http(status: status, message: "no")))
            let store = store()
            await store.refresh()
            #expect(!store.isAvailable && store.loading == .loaded, "\(status)")
        }
    }

    @Test("a read that fails says so, and does not take away a screen that worked")
    func failure() async {
        let store = store()
        await store.refresh()
        source.set(tickets: .failure(NodeError.http(status: 503, message: "down")))
        await store.refresh()
        #expect(store.isAvailable && store.orgs.count == 1)
        guard case .failed = store.loading else {
            Issue.record("the failure is said: \(store.loading)")
            return
        }
    }

    @Test("finished epics are set apart from the groups, and an org with only finished epics is not empty")
    func finished() async throws {
        let sample = Fixture.decode(OrgTicketsAnswer.self, "tickets")
        let team = try #require(sample.teams.first)
        let epic = try #require(team.epics.first)
        let done = TicketEpic(
            ticket: Ticket(ref: epic.ticket.ref, title: epic.ticket.title, status: .done),
            children: epic.children.map { Ticket(ref: $0.ref, title: $0.title, status: .done) }
        )
        let answer = OrgTicketsAnswer(
            org: sample.org, generatedAt: sample.generatedAt,
            teams: [TeamTickets(org: team.org, team: team.team, generatedAt: team.generatedAt, epics: [done], withoutEpic: [])], unavailable: []
        )
        source.set(tickets: .success(answer))
        let store = store()
        await store.refresh()
        let org = try #require(store.orgs.first)
        #expect(org.openEpics.isEmpty && org.finishedEpics.map(\.item.id) == ["app#10"] && !org.isEmpty)
    }

    @Test("the screen groups by the effective priority the runtime gave, for epics and for tickets in no epic alike")
    func groupsByEffective() async throws {
        let epic = TicketEpic(ticket: Ticket(ref: "app#1", title: "e", status: .next, priority: .low, effectivePriority: .high), children: [])
        let loose = Ticket(ref: "app#2", title: "t", status: .next, priority: .low, effectivePriority: .highest)
        let answer = OrgTicketsAnswer(
            org: "acme", generatedAt: "2026-11-24T12:00:00Z",
            teams: [TeamTickets(org: "acme", team: "app", generatedAt: "2026-11-24T12:00:00Z", epics: [epic], withoutEpic: [loose])], unavailable: []
        )
        source.set(tickets: .success(answer))
        let store = store()
        await store.refresh()
        let org = try #require(store.orgs.first)
        #expect(org.openEpics.map(\.group) == [.priority(.high)])
        #expect(org.withoutEpic.map(\.group) == [.priority(.highest)])
    }
}
