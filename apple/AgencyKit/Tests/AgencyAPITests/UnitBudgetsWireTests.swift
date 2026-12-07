import Foundation
import Testing
@testable import AgencyAPI

@Suite("The weekly budgets of the units")
struct UnitBudgetsWireTests {
    private func decode(_ json: String) throws -> UnitBudgets {
        try JSONDecoder().decode(UnitBudgets.self, from: Data(json.utf8))
    }

    private func row(_ fields: String) -> String { #"{"org":"acme","weekStart":"2026-11-30","total":{"spentUsd":1},"units":[{"unit":"a",\#(fields)}]}"# }

    @Test("the node's own sample is read as it is: each unit's cap, spend, state, what it gave down and whether that is more than it has")
    func sample() throws {
        let budgets = try JSONDecoder().decode(UnitBudgets.self, from: Fixtures.sample("unitbudgets"))
        #expect(budgets.org == "acme" && budgets.weekStart == "2026-11-30")
        #expect(budgets.total == UnitBudget(unit: nil, capUsd: 1000, spentUsd: 604.5, state: .ok, isPartial: true))
        let dev = try #require(budgets.units.first { $0.unit == "dev" })
        #expect(dev == UnitBudget(unit: "dev", capUsd: 500, spentUsd: 430.25, state: .warning, givenUsd: 600, isExceeded: true))
        // A unit with no budget has no state, which is not a budget of 0.
        let ios = try #require(budgets.units.first { $0.unit == "app-ios" })
        #expect(ios.capUsd == nil && ios.state == nil && ios.spentUsd == 40)
    }

    @Test("a state the app does not know is read as unknown, and never as one it knows")
    func unknownState() throws {
        #expect(try decode(row(#""capUsd":5,"spentUsd":1,"state":"critical""#)).units[0].state == .unknown)
    }

    @Test("an answer that contradicts itself is refused, never drawn", arguments: [
        #""spentUsd":1,"state":"ok""#,
        #""capUsd":5,"spentUsd":1"#,
        #""capUsd":5,"spentUsd":1,"state":"ok","givenUsd":9"#,
        #""capUsd":5,"spentUsd":1,"state":"ok","givenUsd":3,"exceeded":true"#,
        #""capUsd":5,"spentUsd":-1,"state":"ok""#,
        #""capUsd":-5,"spentUsd":1,"state":"ok""#,
        #""spentUsd":"1""#,
        #""capUsd":5,"state":"ok""#,
    ])
    func refused(fields: String) {
        #expect(throws: DecodingError.self) { try decode(row(fields)) }
    }

    @Test("the excess is told exactly when more was given than the unit has")
    func exceeded() throws {
        #expect(try decode(row(#""capUsd":5,"spentUsd":1,"state":"ok","givenUsd":9,"exceeded":true"#)).units[0].isExceeded)
        #expect(try !decode(row(#""capUsd":5,"spentUsd":1,"state":"ok","givenUsd":5"#)).units[0].isExceeded)
    }

    @Test("the identities are those of the form: no unit in the org's row, one in each unit's, none twice, and the week is a real day", arguments: [
        #"{"org":"acme","weekStart":"2026-11-30","total":{"unit":"x","spentUsd":1},"units":[]}"#,
        #"{"org":"acme","weekStart":"2026-11-30","total":{"spentUsd":1},"units":[{"spentUsd":1}]}"#,
        #"{"org":"acme","weekStart":"2026-11-30","total":{"spentUsd":1},"units":[{"unit":"a","spentUsd":1},{"unit":"a","spentUsd":2}]}"#,
        #"{"org":"acme","weekStart":"2026-02-30","total":{"spentUsd":1},"units":[]}"#,
        #"{"org":"acme","weekStart":"26-11-30","total":{"spentUsd":1},"units":[]}"#,
        #"{"weekStart":"2026-11-30","total":{"spentUsd":1},"units":[]}"#,
    ])
    func identities(json: String) {
        #expect(throws: DecodingError.self) { try decode(json) }
    }

    @Test("the budgets are asked for at the org's own path, and a node without them answers 404")
    func asked() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/ac%2Fme/budget", HTTPResponse(status: 200, body: try Fixtures.sample("unitbudgets"))),
            ("GET /api/orgs/acme/budget", json(#"{"error":"not found"}"#, status: 404)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        #expect(try await client.unitBudgets(org: "ac/me").units.count == 7)
        await #expect(throws: NodeError.http(status: 404, message: "not found")) { try await client.unitBudgets(org: "acme") }
    }

    @Test("the capability is named `unitBudgets`")
    func capability() {
        #expect(About(capabilities: ["unitBudgets"]).has(.unitBudgets))
        #expect(!About(capabilities: ["budget"]).has(.unitBudgets))
    }
}
