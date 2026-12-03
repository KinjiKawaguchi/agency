@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class OwnerTickets: TicketsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var failures: [String: Error] = [:]
    private var capabilities = ["tickets"]

    func fail(_ org: String, with error: Error?) { lock.withLock { failures[org] = error } }
    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }

    func me() async throws -> Me {
        try JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[
        {"id":"acme","isRoot":true,"label":"Acme","teams":[]},{"id":"lab","isRoot":false,"label":"Lab","teams":[]}]}
        """#.utf8))
    }

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }

    func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        if let error = lock.withLock({ failures[org] }) { throw error }
        return OrgTicketsAnswer(org: org, generatedAt: "2026-12-02T12:00:00Z", teams: [], unavailable: [])
    }
}

/// Whether the タスク tab of a unit is there, as the owner's read of the org's tickets says (`TicketsStore.access(of:)`).
@MainActor
@Suite("Whether the viewer has the tasks of an org")
struct TicketsAccessTests {
    private func store(_ source: OwnerTickets) -> TicketsStore { TicketsStore(source: source, retry: .never) }

    @Test("before any read is done the tab is awaited, and after one that worked it is there")
    func loadingThenAvailable() async {
        let store = store(OwnerTickets())
        #expect(store.access(of: "acme") == .loading)
        await store.refresh()
        #expect(store.access(of: "acme") == .available && store.access(of: "lab") == .available)
    }

    @Test("an org the owner may not read (403, 404) has no tab, and nothing is said of it, while another org that was read keeps its own")
    func refused() async {
        let source = OwnerTickets()
        source.fail("lab", with: NodeError.http(status: 403, message: nil))
        let store = store(source)
        await store.refresh()
        #expect(store.access(of: "acme") == .available && store.access(of: "lab") == .none)
        source.fail("lab", with: NodeError.http(status: 404, message: nil))
        await store.refresh()
        #expect(store.access(of: "lab") == .none)
    }

    @Test("a node that does not list the capability has no tab for any org")
    func noCapability() async {
        let source = OwnerTickets()
        source.set(capabilities: [])
        let store = store(source)
        await store.refresh()
        #expect(store.access(of: "acme") == .none)
    }

    @Test("a read that failed is not an answer: the tab stays and its frame says what is the matter, and it is there once the read works")
    func failed() async {
        let source = OwnerTickets()
        source.fail("acme", with: NodeError.http(status: 500, message: nil))
        source.fail("lab", with: NodeError.http(status: 500, message: nil))
        let store = store(source)
        await store.refresh()
        #expect(store.access(of: "acme") == .unknown, "the first read failed: not asked as refused")
        source.fail("acme", with: nil)
        source.fail("lab", with: nil)
        await store.refresh()
        #expect(store.access(of: "acme") == .available)
    }

    @Test("what is said of a read that failed: why an org never read could not be, and that the rows are the earlier ones with when they were read; nothing for a read that worked")
    func readNotice() async {
        let source = OwnerTickets()
        let store = store(source)
        await store.refresh()
        #expect(store.orgs.first { $0.id == "acme" }?.readNotice == nil)
        source.fail("acme", with: NodeError.http(status: 500, message: nil))
        await store.refresh()
        let stale = store.orgs.first { $0.id == "acme" }
        #expect(stale?.isStale == true && stale?.readNotice?.isEmpty == false)
        #expect(stale?.readNotice == stale?.readAt.map { Ja.Tickets.stale(readAt: JaFormat.dateTime($0), reason: stale?.failure ?? "") })
        let never = OwnerTickets()
        never.fail("lab", with: NodeError.http(status: 500, message: nil))
        let fresh = self.store(never)
        await fresh.refresh()
        let unread = fresh.orgs.first { $0.id == "lab" }
        #expect(unread?.answer == nil && unread?.readNotice == unread?.failure.map { Ja.Tickets.unreadable($0) })
    }

    @Test("an org read before keeps its tab when the next read fails, and one never read says unknown while another was read")
    func staleAndPartial() async {
        let source = OwnerTickets()
        let store = store(source)
        await store.refresh()
        source.fail("acme", with: NodeError.http(status: 500, message: nil))
        await store.refresh()
        #expect(store.access(of: "acme") == .available, "what was read stays")
        let other = OwnerTickets()
        other.fail("lab", with: NodeError.http(status: 500, message: nil))
        let partial = self.store(other)
        await partial.refresh()
        #expect(partial.access(of: "acme") == .available && partial.access(of: "lab") == .unknown)
    }
}
