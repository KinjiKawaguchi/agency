import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The readings on a unit's goal tab")
struct UnitReadingsTests {
    private func reading(_ team: String, _ epic: String, title: String? = nil, overlapping: [String] = []) throws -> ReadingLine {
        let titleField = title.map { #","epicTitle":"\#($0)""# } ?? ""
        let overlap = overlapping.map { "\"\($0)\"" }.joined(separator: ",")
        let json = #"""
        {"team":"\#(team)","epic":"\#(epic)"\#(titleField),"kpi":"activation","shippedOn":"2026-11-10","state":"ready","before":{"kpi":"activation","date":"2026-11-01","value":40,"source":{"kind":"manual"},"enteredAt":"2026-11-02T00:00:00Z","enteredBy":"owner"},"after":{"kpi":"activation","date":"2026-11-20","value":45,"source":{"kind":"manual"},"enteredAt":"2026-11-21T00:00:00Z","enteredBy":"owner"},"change":5,"overlapping":[\#(overlap)]}
        """#
        return ReadingLine(reading: try JSONDecoder().decode(AimReading.self, from: Data(json.utf8)), kpi: nil)
    }

    private let labels = ["web": "Web", "app": "App"]

    @Test("a reading is under its own team only, teams in the order of the answer, the rows of a team in the order of the answer")
    func byTeam() throws {
        let lines = [try reading("web", "login", title: "Login"), try reading("app", "search", title: "Search"), try reading("web", "banner")]
        guard case .teams(let teams) = UnitReadings.body(of: .lines(lines), access: .available, teamIDs: ["app", "web"], labels: labels) else { Issue.record("no teams"); return }
        #expect(teams.map(\.heading) == ["Web チーム", "App チーム"])
        #expect(teams[0].rows.map(\.epic) == ["Login", "banner"] && teams[1].rows.map(\.epic) == ["Search"])
    }

    @Test("only the readings of the unit's teams are drawn, and a team the chart has no label for is named by its id")
    func scope() throws {
        let lines = [try reading("web", "login"), try reading("ops", "alert")]
        guard case .teams(let teams) = UnitReadings.body(of: .lines(lines), access: .available, teamIDs: ["ops"], labels: labels) else { Issue.record("no teams"); return }
        #expect(teams.map(\.heading) == ["ops チーム"] && teams.flatMap(\.rows).map(\.epic) == ["alert"])
        #expect(UnitReadings.body(of: .lines(lines), access: .available, teamIDs: ["app"], labels: labels) == .none, "no aim in the unit's teams says so")
        #expect(UnitReadings.body(of: .lines([]), access: .available, teamIDs: ["app"], labels: labels) == .none)
    }

    @Test("works that cannot be told apart are named by their titles, and by their reference where no title is known")
    func overlap() throws {
        let lines = [try reading("web", "login", title: "Login", overlapping: ["search", "faq"]), try reading("app", "search", title: "Search")]
        guard case .teams(let teams) = UnitReadings.body(of: .lines(lines), access: .available, teamIDs: ["app", "web"], labels: labels) else { Issue.record("no teams"); return }
        let login = teams[0]
        #expect(login.overlap(of: login.rows[0]) == "同じ期間に完了した次の仕事とは区別できません: Search, faq")
        #expect(teams[1].overlap(of: teams[1].rows[0]) == nil)
    }

    @Test("a viewer, a read that has not answered, one that failed, and an answer the node does not serve are told apart")
    func states() throws {
        let lines = OrgReadings.lines([try reading("app", "search")])
        #expect(UnitReadings.body(of: lines, access: .none, teamIDs: ["app"], labels: labels) == .hidden, "not the viewer's: nothing at all")
        #expect(UnitReadings.body(of: nil, access: .loading, teamIDs: ["app"], labels: labels) == .loading)
        #expect(UnitReadings.body(of: nil, access: .available, teamIDs: ["app"], labels: labels) == .loading)
        #expect(UnitReadings.body(of: lines, access: .unknown, teamIDs: ["app"], labels: labels) == .unread, "the org's read failed")
        #expect(UnitReadings.body(of: .failed("down"), access: .available, teamIDs: ["app"], labels: labels) == .unread)
        #expect(UnitReadings.body(of: .unavailable, access: .available, teamIDs: ["app"], labels: labels) == .hidden, "a node that does not serve them says nothing")
    }
}
