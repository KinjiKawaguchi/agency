import AgencyProtocol
import Foundation
import Testing
@testable import AgencyAPI

@Suite("Who may write to a team's agents, on the wire")
struct TalkCustodyWireTests {
    private func answer(_ text: String) throws -> TalkCustodyAnswer {
        try JSONDecoder().decode(TalkCustodyAnswer.self, from: Data(text.utf8))
    }

    @Test("a held change and a signed one are read")
    func shapes() throws {
        #expect(try answer(#"{"pending":"h-1","message":"waits for the owner"}"#) == .held(pending: "h-1"))
        #expect(try answer(#"{"org":"acme","team":"dev","version":4}"#) == .changed(org: "acme", team: "dev", version: 4))
    }

    @Test("an answer of neither shape is no change", arguments: [
        #"{}"#, #"[]"#, #"{"pending":"","message":"m"}"#, #"{"pending":"h","message":""}"#, #"{"pending":"h"}"#,
        #"{"pending":"h","message":"m","version":3}"#, #"{"org":"acme","team":"dev"}"#, #"{"org":"acme","team":"dev","version":-1}"#,
        #"{"org":"acme","version":1}"#, #"{"team":"dev","version":1}"#,
    ])
    func malformed(text: String) {
        #expect(throws: (any Error).self) { try answer(text) }
    }

    @Test("the change goes to the team's route with the write token, and the body says only the list")
    func route() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-12-24T12:00:00Z"}"#)),
            ("POST /api/orgs/a%2Fb/teams/c%20d/talk-custody", json(#"{"pending":"h-1","message":"waits"}"#, status: 202)),
            ("POST /api/orgs/acme/teams/dev/talk-custody", json(#"{"org":"acme","team":"dev","version":2}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        let held = try await client.setTalkCustody(org: "a/b", team: "c d", custody: [.hardware, .browser])
        let changed = try await client.setTalkCustody(org: "acme", team: "dev", custody: [.hardware])
        #expect(held == .held(pending: "h-1"))
        #expect(changed == .changed(org: "acme", team: "dev", version: 2))
        let posts = transport.requests.filter { $0.method == "POST" }
        #expect(posts.allSatisfy { $0.headers["x-agency-token"] == "w-1" })
        #expect(posts.map { $0.body.flatMap { String(data: $0, encoding: .utf8) } } == [#"{"custody":["hardware","browser"]}"#, #"{"custody":["hardware"]}"#])
    }

    @Test("the answer of a signed change for another team is no answer to this change", arguments: [
        #"{"org":"acme","team":"ops","version":2}"#, #"{"org":"beta","team":"dev","version":2}"#,
    ])
    func otherTeam(text: String) async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-12-24T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/teams/dev/talk-custody", json(text)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        await #expect(throws: NodeError.self) { try await client.setTalkCustody(org: "acme", team: "dev", custody: [.hardware]) }
    }

    @Test("the chart says who may write only when the definition does")
    func chartTeam() throws {
        let decoder = JSONDecoder()
        let said = try decoder.decode(ChartTeam.self, from: Data(#"{"node":"https://node.example.com","talkCustody":["hardware","browser","later"]}"#.utf8))
        #expect(said.talkCustody == [.hardware, .browser, .unknown])
        let silent = try decoder.decode(ChartTeam.self, from: Data(#"{"node":"https://node.example.com"}"#.utf8))
        #expect(silent.talkCustody == nil)
        let about = try decoder.decode(About.self, from: Data(#"{"capabilities":["talkCustodyChanges"]}"#.utf8))
        #expect(about.has(.talkCustodyChanges))
    }
}
