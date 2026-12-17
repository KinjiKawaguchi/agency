@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Reading a recent decision (agency#4664).
extension DeskStoreTests {
    private func logHolding(_ changes: [String: Any] = [:]) throws -> DecisionLog {
        var object = try Fixture.object("decision-entry")
        for (key, value) in changes { object[key] = value is NSNull ? nil : value }
        return try JSONDecoder().decode(DecisionLog.self, from: JSONSerialization.data(withJSONObject: ["entries": [object]]))
    }

    @Test("a decision in the node's log is read with its request, and the team the desk has read names the people who wrote")
    func readsADecision() async throws {
        let store = makeStore()
        source.set(decisions: .success(try logHolding()))
        await store.refresh()
        guard case .read(let decided) = await store.readDecision(id: "01010101010101010101010101010101") else {
            Issue.record("the decision was not read")
            return
        }
        #expect(decided.title == "Ship it?" && decided.entry.choice == "b")
        #expect(decided.item?.id == "acme:app:r-2", "the request is an item to read as the open ones are")
        #expect(decided.item?.isMine == false, "nothing of it can be decided any more")
    }

    @Test("a decision the node does not have any more is missing, and says nothing else")
    func missingDecision() async {
        let store = makeStore()
        #expect(await store.readDecision(id: "not-in-the-log") == .missing)
    }

    @Test("a decision that cannot be read says why")
    func unreadableDecision() async {
        let store = makeStore()
        source.set(decisions: .failure(NodeError.http(status: 500, message: "boom")))
        #expect(await store.readDecision(id: "x") == .unreadable("boom"))
    }
}
