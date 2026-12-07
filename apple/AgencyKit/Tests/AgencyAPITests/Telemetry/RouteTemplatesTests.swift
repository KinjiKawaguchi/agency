import Foundation
import Testing
@testable import AgencyAPI

@Suite("The routes a client may name")
struct RouteTemplatesTests {
    private func listed(from file: String = #filePath) throws -> [String] {
        // Tests/AgencyAPITests/Telemetry/RouteTemplatesTests.swift: six levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let data = try Data(contentsOf: url.appendingPathComponent("testdata/route-templates.json"))
        return try JSONDecoder().decode(Listing.self, from: data).routes
    }

    private struct Listing: Decodable { let routes: [String] }

    /// `AGENCY_WRITE_FIXTURES=1` writes the app's table from the node's list instead of comparing, the way the node's own fixtures are written.
    private func writeTable(_ routes: [String], from file: String = #filePath) throws {
        // Tests/AgencyAPITests/Telemetry/RouteTemplatesTests.swift: four levels up is the package.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        url.appendPathComponent("Sources/AgencyAPI/Telemetry/RouteTemplatesList.swift")
        try Self.tableSource(of: routes).write(to: url, atomically: true, encoding: .utf8)
    }

    static func tableSource(of routes: [String]) -> String {
        let lines = routes.map { "        \"\($0)\",\n" }.joined()
        return """
        // Written by RouteTemplatesTests from testdata/route-templates.json: run `AGENCY_WRITE_FIXTURES=1 swift test --filter RouteTemplatesTests` in
        // apple/AgencyKit after the node's routes change, and commit the file. Do not edit it by hand.

        extension RouteTemplates {
            /// The routes a client may name, in the order of `testdata/route-templates.json`.
            public static let all: [String] = [
        \(lines)    ]
        }

        """
    }

    @Test("the app's table is the node's list, in the same order")
    func sameAsTheFile() throws {
        let routes = try listed()
        if ProcessInfo.processInfo.environment["AGENCY_WRITE_FIXTURES"] == "1" {
            try writeTable(routes)
            return
        }
        #expect(
            RouteTemplates.all == routes,
            "the app's table is not testdata/route-templates.json; run AGENCY_WRITE_FIXTURES=1 swift test --filter RouteTemplatesTests in apple/AgencyKit and commit RouteTemplatesList.swift"
        )
    }

    @Test("a call is named by its template, whatever its ids and query")
    func templates() {
        let cases: [(String, String, String?)] = [
            ("GET", "/api/me", "GET /api/me"),
            ("GET", "/api/orgs/acme/teams/app/view", "GET /api/orgs/{org}/teams/{team}/view"),
            ("GET", "/api/orgs/acme/teams/app/usage?days=7", "GET /api/orgs/{org}/teams/{team}/usage"),
            ("POST", "/api/orgs/acme/teams/app/envelopes", "POST /api/orgs/{org}/teams/{team}/envelopes"),
            ("GET", "/api/orgs/acme", "GET /api/orgs/{org}"),
            ("GET", "/api/metrics?days=7&hourBuckets=1", "GET /api/metrics"),
            ("DELETE", "/api/push/tokens/ab%2Fcd", "DELETE /api/push/tokens/{token}"),
            ("GET", "/api/orgs/acme/teams/app/budget", "GET /api/orgs/{org}/teams/{team}/budget"),
        ]
        for (method, path, expected) in cases {
            #expect(RouteTemplates.template(method: method, path: path) == expected, Comment(rawValue: "\(method) \(path)"))
        }
    }

    @Test("what is none of the listed routes is not named: another method, an extra or a missing segment, an empty id, the reports themselves")
    func notListed() {
        let none: [(String, String)] = [
            ("POST", "/api/me"), ("GET", "/api/me/extra"), ("GET", "/api/orgs//view"), ("GET", "/api/orgs/acme/teams/app"),
            ("GET", "/api/orgs/acme/teams//view"), ("POST", "/api/telemetry"), ("POST", "/api/diagnostics"), ("POST", "/app/redeem"), ("GET", "/fed/v1/orgs/acme/about"),
            ("GET", "/api/orgs/acme/teams/app/view/"), ("GET", ""), ("GET", "api/me"), ("get", "/api/me"),
        ]
        for (method, path) in none {
            #expect(RouteTemplates.template(method: method, path: path) == nil, Comment(rawValue: "\(method) \(path)"))
        }
    }
}
