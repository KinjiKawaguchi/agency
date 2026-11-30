@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// An explanation is drawn only from a node that lists the capability `richRequests`.
extension DeskStoreTests {
    private func itemWithExplanation(from file: String = #filePath) throws -> DeskItem {
        // Tests/AgencyModelTests/DeskStore/<file>: six levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let data = try Data(contentsOf: url.appendingPathComponent("testdata/request-explanation.sample.json"))
        var request = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        request["id"] = "r-rich"
        request.removeValue(forKey: "to")
        let team = Teams.team(addRequests: [request])
        return try #require(Desk.openItems([team]).first { $0.id.hasSuffix("r-rich") })
    }

    @Test("a request's explanation is none until the node says it lists richRequests, and none from a node that does not")
    func explanationFollowsTheCapability() throws {
        let item = try itemWithExplanation()
        #expect(item.request.explanation != nil, "the request carries it")
        let store = makeStore()
        #expect(store.explanation(of: item) == nil, "before the node has said what it has")
        store.nodeSaid(About(capabilities: ["tickets"]))
        #expect(store.explanation(of: item) == nil && !store.listsRichRequests)
        store.nodeSaid(About(capabilities: ["tickets", "richRequests"]))
        #expect(store.explanation(of: item) == item.request.explanation && store.listsRichRequests)
        store.nodeSaid(nil)
        #expect(store.explanation(of: item) == nil, "a node that was not read draws none")
    }
}
