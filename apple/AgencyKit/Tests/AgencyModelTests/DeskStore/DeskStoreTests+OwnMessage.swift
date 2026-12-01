@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The desk marks a message of a thread as the reader's own by the account id the node's `/api/me` names, whatever the team's runtime calls the one who decided.
extension DeskStoreTests {
    @Test("a message whose `by` is the account of this node is the reader's own, in the desk's items, and one of another member is not")
    func ownMessagesByAccount() async throws {
        let account = Fixture.decode(Me.self, "me").account.id
        let thread: [[String: Any]] = [
            ["from": "owner", "by": account, "text": "mine", "at": "2026-11-24T13:00:00Z"],
            ["from": "owner", "by": "someone-else", "text": "another member's, the same runtime name", "at": "2026-11-24T13:01:00Z"],
        ]
        let request = Teams.request(to: "owner").merging(["id": "own-thread", "thread": thread]) { _, new in new }
        let snapshot = Teams.snapshot(reader: nil, addRequests: [request])
        source.set(snapshot: { _, _ in snapshot })
        let store = makeStore()
        await store.refresh()
        let items = store.items.filter { $0.request.id == "own-thread" }
        #expect(!items.isEmpty)
        #expect(items.allSatisfy { $0.threadIsFromViewer == [true, false] })
    }
}
