import Foundation
import Testing
@testable import AgencyAPI

@Suite("Which version each node holds, on the wire")
struct OrgConvergenceWireTests {
    private func decode(_ json: String) throws -> OrgConvergence {
        try JSONDecoder().decode(OrgConvergence.self, from: Data(json.utf8))
    }

    /// The four ways a node is shown: up to date, late with a team in each state, unreachable with a code, and not offering the read.
    static let answer = #"""
    {"org":"acme","newest":{"version":7,"since":"2026-12-13T09:00:00Z"},"nodes":[
     {"node":{"origin":"https://home.example","label":"Home"},"isHome":true,"state":"read","version":7,"tookAt":"2026-12-13T09:00:00Z","isLate":false,
      "teams":[{"team":"app","state":"running","applied":7}]},
     {"node":{"origin":"https://lab.example","label":"Lab"},"isHome":false,"state":"read","version":6,"isLate":true,
      "teams":[{"team":"app","state":"running"},{"team":"site","state":"notStarted"},{"team":"docs","state":"notConfigured"}]},
     {"node":{"origin":"https://gone.example","label":"Gone"},"isHome":false,"state":"unreachable","reason":"It did not answer.","code":"couldNotReach"},
     {"node":{"origin":"https://old.example","label":"Old"},"isHome":false,"state":"notOffered","release":"0.4.1"}]}
    """#

    @Test("an answer is read as the node wrote it: the newest, each node, its state and its teams")
    func read() throws {
        let read = try decode(Self.answer)
        #expect(read.org == "acme" && read.newest.version == 7 && read.newest.since?.text == "2026-12-13T09:00:00Z")
        #expect(read.nodes.map(\.label) == ["Home", "Lab", "Gone", "Old"] && read.nodes.map(\.isHome) == [true, false, false, false])
        guard case .read(let version, let tookAt, let isLate, let teams) = read.nodes[1].state else { Issue.record("the late node was read"); return }
        #expect(version == 6 && tookAt == nil && isLate)
        #expect(teams == [TeamConvergence(team: "app", state: .running(applied: nil)), TeamConvergence(team: "site", state: .notStarted), TeamConvergence(team: "docs", state: .notConfigured)])
        #expect(read.nodes[2].state == .unreachable(reason: "It did not answer.", code: .couldNotReach))
        #expect(read.nodes[3].state == .notOffered(release: "0.4.1"))
        guard case .read(_, let homeTook, false, let homeTeams) = read.nodes[0].state else { Issue.record("the home node was read"); return }
        #expect(homeTook?.text == "2026-12-13T09:00:00Z" && homeTeams == [TeamConvergence(team: "app", state: .running(applied: 7))])
    }

    @Test("no time for the newest is none, not a guess")
    func noSince() throws {
        #expect(try decode(Self.answer.replacingOccurrences(of: #","since":"2026-12-13T09:00:00Z""#, with: "")).newest.since == nil)
    }

    @Test("what another node wrote is made printable and one line, and a state or a code this app does not know is kept as unknown")
    func untrusted() throws {
        var text = Self.answer.replacingOccurrences(of: "\"Lab\"", with: "\"La\\u202Eb\"").replacingOccurrences(of: "0.4.1", with: "0.\\u200B4")
        text = text.replacingOccurrences(of: "It did not answer.", with: String(repeating: "A long sentence.\\n", count: 40))
        let read = try decode(text)
        #expect(read.nodes[1].label == "La?b")
        #expect(read.nodes[3].state == .notOffered(release: "0.?4"))
        guard case .unreachable(let reason, _) = read.nodes[2].state else { Issue.record("unreachable"); return }
        #expect(reason.count <= 201 && reason.hasSuffix("…") && !reason.contains("\n"))
        let newer = try decode(Self.answer.replacingOccurrences(of: "\"couldNotReach\"", with: "\"somethingNew\"").replacingOccurrences(of: "\"notStarted\"", with: "\"paused\""))
        #expect(newer.nodes[2].state == .unreachable(reason: "It did not answer.", code: .unknown))
        guard case .read(_, _, _, let teams) = newer.nodes[1].state else { Issue.record("read"); return }
        #expect(teams[1].state == .unknown)
    }

    @Test("a team named as long as an id may be, or with digits and hyphens, is read")
    func longestTeam() throws {
        let longest = String(repeating: "a", count: 40)
        let read = try decode(Self.answer.replacingOccurrences(of: #""team":"site""#, with: #""team":"\#(longest)""#).replacingOccurrences(of: #""team":"docs""#, with: #""team":"0-docs-2""#))
        guard case .read(_, _, _, let teams) = read.nodes[1].state else { Issue.record("the late node was read"); return }
        #expect(teams.map(\.team) == ["app", longest, "0-docs-2"])
    }

    @Test("a version is a whole number up to the largest the web reads")
    func versions() throws {
        #expect(try decode(Self.answer.replacingOccurrences(of: #""version":7,"since""#, with: #""version":9007199254740991,"since""#)).newest.version == 9_007_199_254_740_991)
        #expect(try decode(Self.answer.replacingOccurrences(of: #""version":7,"since""#, with: #""version":0,"since""#)).newest.version == 0)
    }

    @Test("an answer that is not what the route describes is a failed read", arguments: [
        (#""newest":{"version":7,"since":"2026-12-13T09:00:00Z"},"#, ""),
        (#""nodes":["#, #""nodes":{"a":[1]}, "ignored":["#),
        (#""version":7,"since""#, #""version":-1,"since""#),
        (#""version":7,"since""#, #""version":7.5,"since""#),
        (#""version":7,"since""#, #""version":"7","since""#),
        (#""version":7,"since""#, #""version":9007199254740992,"since""#),
        (#""since":"2026-12-13T09:00:00Z"}"#, #""since":"yesterday"}"#),
        (#""label":"Home""#, #""label":"""#),
        (#""origin":"https://home.example","#, ""),
        (#""isHome":true,"#, ""),
        (#""state":"notOffered""#, #""state":"asleep""#),
        (#""isLate":true,"#, ""),
        (#""isLate":true"#, #""isLate":"true""#),
        (#""version":7,"tookAt""#, #""tookAt""#),
        (#""teams":[{"team":"app","state":"running","applied":7}]"#, #""teams":4"#),
        (#"{"team":"site","#, "{"),
        (#"{"team":"site","state":"notStarted"}"#, #"{"team":"","state":"notStarted"}"#),
        (#"{"team":"site","state":"notStarted"}"#, #"{"team":"Site","state":"notStarted"}"#),
        (#"{"team":"site","state":"notStarted"}"#, #"{"team":"-site","state":"notStarted"}"#),
        (#"{"team":"site","state":"notStarted"}"#, #"{"team":"my site","state":"notStarted"}"#),
        (#"{"team":"site","state":"notStarted"}"#, #"{"team":"\#(String(repeating: "a", count: 41))","state":"notStarted"}"#),
        (#""applied":7"#, #""applied":-2"#),
        (#""reason":"It did not answer.","#, ""),
        (#""reason":"It did not answer.""#, #""reason":"""#),
        (#","code":"couldNotReach""#, ""),
        (#""release":"0.4.1""#, #""release":"""#),
    ] as [(String, String)])
    func notWhatTheRouteDescribes(old: String, new: String) {
        let body = Self.answer.replacingOccurrences(of: old, with: new)
        #expect(body != Self.answer, "the case changes the answer")
        #expect(throws: DecodingError.self) { try decode(body) }
    }

    @Test("the versions are asked for at the org's own path, and a node without them answers 404")
    func asked() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/ac%2Fme/convergence", json(Self.answer.replacingOccurrences(of: "\"org\":\"acme\"", with: "\"org\":\"ac/me\""))),
            ("GET /api/orgs/acme/convergence", json(#"{"error":"not found"}"#, status: 404)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        #expect(try await client.orgConvergence(org: "ac/me").nodes.count == 4)
        await #expect(throws: NodeError.http(status: 404, message: "not found")) { try await client.orgConvergence(org: "acme") }
    }

    @Test("the capability is named `convergence`")
    func capability() {
        #expect(About(capabilities: ["convergence"]).has(.convergence))
        #expect(!About(capabilities: ["projectProgress"]).has(.convergence))
    }
}
