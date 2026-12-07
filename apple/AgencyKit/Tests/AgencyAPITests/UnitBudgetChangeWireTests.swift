import Foundation
import Testing
@testable import AgencyAPI

@Suite("A unit's budget change on the wire")
struct UnitBudgetChangeWireTests {
    private func answer(_ text: String) throws -> UnitBudgetChangeAnswer {
        try JSONDecoder().decode(UnitBudgetChangeAnswer.self, from: Data(text.utf8))
    }

    @Test("a held change and a signed one are read, each with the units it leaves over their budget")
    func shapes() throws {
        #expect(try answer(#"{"pending":"h-1","message":"waits for the owner","exceeded":["top"]}"#) == .held(pending: "h-1", exceeded: ["top"]))
        #expect(try answer(#"{"org":"acme","unit":"dev","version":4,"exceeded":[]}"#) == .changed(org: "acme", unit: "dev", version: 4, exceeded: []))
        #expect(try answer(#"{"pending":"h-1","message":"m","exceeded":[]}"#).isHeld)
        #expect(try !answer(#"{"org":"acme","unit":"dev","version":0,"exceeded":["a"]}"#).isHeld)
        #expect(try answer(#"{"org":"acme","unit":"dev","version":0,"exceeded":["a","b"]}"#).exceeded == ["a", "b"])
    }

    @Test("an answer of neither shape is no change", arguments: [
        #"{}"#, #"{"exceeded":[]}"#, #"{"pending":"","message":"m","exceeded":[]}"#, #"{"pending":"h","message":"","exceeded":[]}"#,
        #"{"pending":"h","exceeded":[]}"#, #"{"pending":"h","message":"m","version":3,"exceeded":[]}"#, #"{"pending":"h","message":"m"}"#,
        #"{"org":"acme","unit":"dev","exceeded":[]}"#, #"{"org":"acme","unit":"dev","version":-1,"exceeded":[]}"#, #"{"org":"acme","version":1,"exceeded":[]}"#,
        #"{"org":"acme","unit":"dev","version":1,"exceeded":[""]}"#, #"{"org":"acme","unit":"dev","version":1,"exceeded":"top"}"#, #"[]"#,
    ])
    func malformed(text: String) {
        #expect(throws: (any Error).self) { try answer(text) }
    }

    @Test("a set and a clear go to their own routes with the write token, and the body says only the whole dollars or nothing")
    func routes() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/units/dev/budget", json(#"{"pending":"h-1","message":"waits","exceeded":[]}"#, status: 202)),
            ("POST /api/orgs/acme/units/dev/budget/clear", json(#"{"org":"acme","unit":"dev","version":2,"exceeded":[]}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        let set = try await client.setUnitBudget(org: "acme", unit: "dev", weeklyBudgetUsd: 800)
        let clear = try await client.clearUnitBudget(org: "acme", unit: "dev")
        #expect(set == .held(pending: "h-1", exceeded: []))
        #expect(clear == .changed(org: "acme", unit: "dev", version: 2, exceeded: []))
        let posts = transport.requests.filter { $0.method == "POST" }
        #expect(posts.map(\.path) == ["/api/orgs/acme/units/dev/budget", "/api/orgs/acme/units/dev/budget/clear"])
        #expect(posts.allSatisfy { $0.headers["x-agency-token"] == "w-1" })
        #expect(posts.map { $0.body.flatMap { String(data: $0, encoding: .utf8) } } == [#"{"weeklyBudgetUsd":800}"#, "{}"])
    }

    @Test("an id with a slash or a space is one path segment, never two")
    func segments() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/orgs/a%2Fb/units/c%20d/budget", json(#"{"pending":"h","message":"m","exceeded":[]}"#, status: 202)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        _ = try await client.setUnitBudget(org: "a/b", unit: "c d", weeklyBudgetUsd: 1)
        #expect(transport.requests.last?.path == "/api/orgs/a%2Fb/units/c%20d/budget")
    }

    @Test("the answer of a signed change for another org or unit is no answer to this change")
    func otherUnit() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/units/dev/budget", json(#"{"org":"acme","unit":"ops","version":2,"exceeded":[]}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        await #expect(throws: NodeError.self) { try await client.setUnitBudget(org: "acme", unit: "dev", weeklyBudgetUsd: 5) }
    }

    @Test("a held change of a unit's budget is read with its unit and amount, and the capability is named")
    func heldChange() throws {
        let change = try JSONDecoder().decode(RootChangeRef.self, from: Data(#"{"id":"c","org":"acme","receivedAt":"t","kind":"setUnitBudget","unit":"dev","weeklyBudgetUsd":800}"#.utf8))
        #expect(change.unit == "dev" && change.weeklyBudgetUsd == 800)
        let clear = try JSONDecoder().decode(RootChangeRef.self, from: Data(#"{"id":"c","org":"acme","receivedAt":"t","kind":"clearUnitBudget","unit":"dev"}"#.utf8))
        #expect(clear.unit == "dev" && clear.weeklyBudgetUsd == nil)
        let about = try JSONDecoder().decode(About.self, from: Data(#"{"capabilities":["unitBudgetChanges"]}"#.utf8))
        #expect(about.has(.unitBudgetChanges))
    }
}
