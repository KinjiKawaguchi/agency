import Foundation
import Testing
@testable import AgencyAPI

@Suite("How far each project moved, on the wire")
struct ProjectsProgressWireTests {
    private func decode(_ json: String) throws -> ProjectsProgress {
        try JSONDecoder().decode(ProjectsProgress.self, from: Data(json.utf8))
    }

    private func answer(windows: String = "[1,3,5,12,24]", projects: String, rest: String = #""unavailable":[]"#) -> String {
        #"{"org":"acme","generatedAt":"2026-12-07T12:00:00Z","windowHours":\#(windows),"projects":[\#(projects)],\#(rest)}"#
    }

    private func project(_ fields: String = #""team":"app","project":"app#1","counts":[2,0,1,0,0],"lastAt":"2026-12-07T11:30:00Z""#) -> String { "{\(fields)}" }

    @Test("an answer is read as the node wrote it: the windows, each project's counts and last move, the teams not read and the teams cut")
    func read() throws {
        let rest = #""unavailable":[{"team":"web","reason":"the node did not answer"}],"cut":["app"]"#
        let read = try decode(answer(projects: project() + "," + project(#""team":"app","project":"app#2","counts":[0,0,0,0,4],"lastAt":"2026-12-07T01:00:00Z""#), rest: rest))
        #expect(read.org == "acme" && read.windowHours == [1, 3, 5, 12, 24])
        #expect(read.projects.map(\.project) == ["app#1", "app#2"] && read.projects[0].counts == [2, 0, 1, 0, 0])
        #expect(read.projects[1].lastAt.text == "2026-12-07T01:00:00Z")
        #expect(read.unavailable.map(\.team) == ["web"] && read.cut == ["app"])
    }

    @Test("a team that was cut is named only when the node names it; none is none")
    func noCut() throws {
        #expect(try decode(answer(projects: "")).cut.isEmpty)
        #expect(try decode(answer(projects: "")).projects.isEmpty)
    }

    @Test("an answer that is not what the route promises is a failed read", arguments: [
        // windows: none, not rising, equal, from 0, too far back
        "[]", "[3,1]", "[1,1,5]", "[0,3]", "[1,169]",
    ])
    func windows(windows: String) {
        #expect(throws: DecodingError.self) { try decode(answer(windows: windows, projects: "")) }
    }

    @Test("a project is listed because it moved, with one count for each window", arguments: [
        #""team":"app","project":"app#1","counts":[0,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[1,2],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[1,0,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[-1,1,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[5001,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[1,0,0,0,0],"lastAt":"yesterday""#,
        #""team":"","project":"app#1","counts":[1,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"","counts":[1,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#,
        #""team":"app","project":"app#1","counts":[1,0,0,0,0]"#,
    ])
    func projects(fields: String) {
        #expect(throws: DecodingError.self) { try decode(answer(projects: project(fields))) }
    }

    @Test("the tasks done in each window are read as given, and are not given when the node gives none: not zeros")
    func doneCounts() throws {
        let base = #""team":"app","project":"app#1","counts":[2,0,1,0,0],"lastAt":"2026-12-07T11:30:00Z""#
        let split = try decode(answer(projects: project(base + #","doneIn24Hours":4,"doneCounts":[1,0,0,3,0]"#))).projects[0]
        #expect(split.doneCounts == [1, 0, 0, 3, 0] && split.doneIn24Hours == 4)
        let bare = try decode(answer(projects: project(base + #","doneCounts":[1,0,0,3,0]"#))).projects[0]
        #expect(bare.doneCounts == [1, 0, 0, 3, 0] && bare.doneIn24Hours == nil, "a split with no sum for the day is read as it is")
        let none = try decode(answer(projects: project(base))).projects[0]
        #expect(none.doneCounts == nil && none.doneIn24Hours == nil)
    }

    @Test("tasks done by window that are not what the route promises are a failed read", arguments: [
        #","doneIn24Hours":4,"doneCounts":[1,0,0,3]"#,          // one count for each window but one
        #","doneIn24Hours":4,"doneCounts":[1,0,0,3,0,0]"#,     // one more than there are windows
        #","doneIn24Hours":4,"doneCounts":[1,0,0,2,0]"#,        // adding up to less than the tasks done in the day
        #","doneIn24Hours":4,"doneCounts":[1,0,0,4,0]"#,        // adding up to more
        #","doneIn24Hours":3,"doneCounts":[5,0,0,-2,0]"#,       // a count below 0
        #","doneIn24Hours":5001,"doneCounts":[5001,0,0,0,0]"#,  // above what ten reads of 500 hold
        #","doneCounts":[1,0,0,5001,0]"#,
        #","doneCounts":null"#,
        #","doneCounts":4"#,
        #","doneIn24Hours":null"#,
        #","doneIn24Hours":-1"#,
    ])
    func badDoneCounts(extra: String) {
        let base = #""team":"app","project":"app#1","counts":[2,0,1,0,0],"lastAt":"2026-12-07T11:30:00Z""#
        #expect(throws: DecodingError.self) { try decode(answer(projects: project(base + extra))) }
    }

    @Test("the most a window holds is the node's cut, and no more is a count")
    func mostInAWindow() throws {
        #expect(try decode(answer(projects: project(#""team":"app","project":"app#1","counts":[5000,0,0,0,0],"lastAt":"2026-12-07T11:30:00Z""#))).projects[0].counts[0] == 5000)
    }

    @Test("a project twice, and a team with no name in `cut`, are refused")
    func identities() {
        #expect(throws: DecodingError.self) { try decode(answer(projects: project() + "," + project())) }
        #expect(throws: DecodingError.self) { try decode(answer(projects: "", rest: #""unavailable":[],"cut":[""]"#)) }
        #expect(throws: DecodingError.self) { try decode(#"{"generatedAt":"2026-12-07T12:00:00Z","windowHours":[1],"projects":[],"unavailable":[]}"#) }
        #expect(throws: DecodingError.self) { try decode(#"{"org":"acme","generatedAt":"noon","windowHours":[1],"projects":[],"unavailable":[]}"#) }
    }

    @Test("the progress is asked for at the org's own path, and a node without it answers 404")
    func asked() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/ac%2Fme/progress/projects", json(answer(projects: project()))),
            ("GET /api/orgs/acme/progress/projects", json(#"{"error":"not found"}"#, status: 404)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        #expect(try await client.projectsProgress(org: "ac/me").projects.count == 1)
        await #expect(throws: NodeError.http(status: 404, message: "not found")) { try await client.projectsProgress(org: "acme") }
    }

    @Test("the capability is named `projectProgress`")
    func capability() {
        #expect(About(capabilities: ["projectProgress"]).has(.projectProgress))
        #expect(!About(capabilities: ["orgProgress"]).has(.projectProgress))
    }
}
