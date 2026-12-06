@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What the desk's readers see of a read in which a team could not be read. The desk's read is a `Reading`: `loading` until a team has answered, `partial` while a team has no
/// answer, `complete` once every team has one. The menu bar, a tapped notification and the shown team read it through the desk's properties.
extension DeskStoreTests {
    private static let twoTeams = """
    {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[
    {"id":"app","label":"app","location":"local","viewer":"owner"},{"id":"web","label":"web","location":"remote","viewer":"owner"}]}]}
    """

    private func readTwoTeams(failing: Set<String>) async throws -> DeskStore {
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: Data(Self.twoTeams.utf8))))
        source.set { _, team in
            if failing.contains(team) { throw NodeError.http(status: 503, message: "no replica yet") }
            return Fixture.decode(TeamSnapshot.self, "team-snapshot-local")
        }
        let store = makeStore()
        await store.refresh()
        return store
    }

    private func menuBar(_ store: DeskStore) -> MenuBarState {
        MenuBarState(hasHomeNode: true, known: store.knownWaitingCount, isFailed: store.isReadFailing)
    }

    @Test("menu bar: a complete read gives the number, a read of nothing yet gives none, and neither is changed by the desk's reading")
    func menuBarCompleteAndLoading() async throws {
        let store = try await readTwoTeams(failing: [])
        #expect(menuBar(store) == .count(store.waitingCount, isStale: false))
        guard case .complete = store.read else { Issue.record("not complete: \(store.read)"); return }
        let unread = makeStore()
        #expect(unread.read == .loading && menuBar(unread) == .notRead)
    }

    @Test("menu bar: with a team that could not be read the number is of the others and is stale, and with nothing read it is a failed read, never 0")
    func menuBarPartial() async throws {
        let some = try await readTwoTeams(failing: ["web"])
        guard case .partial(_, let missing) = some.read else { Issue.record("not partial: \(some.read)"); return }
        #expect(missing.map(\.part) == ["acme/web"] && missing.first?.state == .unreadable)
        #expect(some.knownWaitingCount == some.waitingCount && some.waitingCount > 0)
        #expect(menuBar(some) == .count(some.waitingCount, isStale: true))

        let none = try await readTwoTeams(failing: ["app", "web"])
        #expect(none.hasAnswer && none.knownWaitingCount == nil, "a desk of teams that could not be read does not say 0")
        #expect(menuBar(none) == .readFailed)
    }

    @Test("a tapped notification: a read that ended with a team unread has ended, so the request it names is looked for; one under way has not")
    func tappedNotification() async throws {
        let store = try await readTwoTeams(failing: ["web"])
        #expect(store.hasReadEnded)
        source.set { _, _ in Fixture.decode(TeamSnapshot.self, "team-snapshot-local") }
        source.holdNextMe()
        let refreshing = Task { await store.refresh() }
        await waitUntil { source.isHolding }
        #expect(!store.hasReadEnded, "a read under way has not ended")
        source.release()
        await refreshing.value
        #expect(store.hasReadEnded)
    }

    @Test("the shown team: a team that could not be read is its own, and a team the account does not have is missing only once every team has answered or failed")
    func shownTeam() async throws {
        let store = try await readTwoTeams(failing: ["web"])
        #expect(store.scope(TeamScope(org: "acme", team: "web")) == .team(label: "web"))
        #expect(store.scope(TeamScope(org: "acme", team: "nowhere")) == .missing(id: "nowhere"))
        #expect(makeStore().scope(TeamScope(org: "acme", team: "nowhere")) == .reading)
    }

    @Test("a team that failed in an earlier read keeps its failure while the next read is under way, so that nothing is said of it twice over")
    func failureStaysUnderWay() async throws {
        let store = try await readTwoTeams(failing: ["web"])
        source.hold(team: "app")
        let refreshing = Task { await store.refresh() }
        await waitUntil { source.isHoldingTeam }
        #expect(store.teamFailures.keys.contains("acme/web"))
        guard case .partial = store.read else { Issue.record("not partial: \(store.read)"); return }
        source.releaseTeam()
        await refreshing.value
    }

    @Test("a read that fails as a whole before anything answered is unreadable, and one that fails after a complete read keeps it with the reason")
    func wholeFailure() async throws {
        source.set(me: .failure(NodeError.http(status: 503, message: "down")))
        let store = makeStore()
        await store.refresh()
        guard case .unreadable(let failures) = store.read else { Issue.record("not unreadable: \(store.read)"); return }
        #expect(failures.first?.why == "HTTP 503" || failures.first?.why == "down")
        source.set(me: .success(Fixture.decode(Me.self, "me")))
        await store.refresh()
        guard case .complete(_, nil) = store.read else { Issue.record("not complete: \(store.read)"); return }
        source.set(me: .failure(NodeError.http(status: 503, message: "down")))
        await store.refresh()
        guard case .complete(_, let refreshFailed?) = store.read else { Issue.record("not kept: \(store.read)"); return }
        #expect(!refreshFailed.isEmpty)
    }
}
