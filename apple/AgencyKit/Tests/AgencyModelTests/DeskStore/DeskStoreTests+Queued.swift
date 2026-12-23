import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

extension DeskStoreTests {
    /// A decision of `kind` about `target` that the node holds as queued.
    private func held(_ kind: String, about target: String, choice: String? = "accept") throws -> DecisionLog {
        let chosen = choice.map { #","choice":"\#($0)""# } ?? ""
        let json = """
        {"entries":[{"decidedAt":"2026-11-27T10:00:00Z","id":"env-9","kind":"\(kind)","org":"acme","state":{"kind":"queued","attempts":0,"nextAt":"2026-11-27T10:05:00Z"},
        "target":"\(target)","team":"app","text":"ok"\(chosen)}]}
        """
        return try JSONDecoder().decode(DecisionLog.self, from: Data(json.utf8))
    }

    /// The fixture's first request as one of `kind`, which an envelope of `answeredBy` about `target` answers.
    private func giveFirstRequest(_ kind: String, answeredBy: String, about target: String, options: [String] = []) {
        source.set(snapshot: { _, _ in
            var object = try Fixture.object("team-snapshot-local")
            var view = object["view"] as! [String: Any]
            var requests = view["requests"] as! [[String: Any]]
            requests[0]["kind"] = kind
            requests[0]["answerWith"] = ["kind": answeredBy, "target": target]
            requests[0]["options"] = options.map { ["key": $0, "text": $0, "isRecommended": false] as [String: Any] }
            view["requests"] = requests
            object["view"] = view
            return try JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: object))
        })
    }

    @Test("a queued decision keeps its request off the pile and the count whatever the request's kind: it is matched by the kind and target that answer the request",
          arguments: [("question", "answer", "r-1"), ("proposal", "answer", "r-1"), ("pendingDecision", "judge", "app#7")])
    func queuedByWhatItAnswers(request: (String, String, String)) async throws {
        let (kind, answeredBy, target) = request
        giveFirstRequest(kind, answeredBy: answeredBy, about: target)
        source.set(decisions: .success(try held(answeredBy, about: target)))
        let store = makeStore()
        await store.refresh()
        #expect(!store.items.map(\.id).contains(first))
        #expect(store.waitingCount == 1)
    }

    @Test("a queued judgement in words keeps its request off the pile, though the request has options: only an answer with no choice is a comment")
    func queuedJudgementInWords() async throws {
        giveFirstRequest("pendingDecision", answeredBy: "judge", about: "app#7", options: ["accept", "reject"])
        source.set(decisions: .success(try held("judge", about: "app#7", choice: nil)))
        let store = makeStore()
        await store.refresh()
        #expect(!store.items.map(\.id).contains(first))
    }

    @Test("a queued decision of another kind, or about the request's id when something else answers it, leaves the request",
          arguments: [("answer", "app#7"), ("judge", "r-1"), ("prioritize", "app#7")])
    func queuedAboutSomethingElse(decision: (String, String)) async throws {
        giveFirstRequest("pendingDecision", answeredBy: "judge", about: "app#7")
        source.set(decisions: .success(try held(decision.0, about: decision.1)))
        let store = makeStore()
        await store.refresh()
        #expect(store.items.map(\.id).contains(first))
        #expect(store.waitingCount == 2)
    }
}
