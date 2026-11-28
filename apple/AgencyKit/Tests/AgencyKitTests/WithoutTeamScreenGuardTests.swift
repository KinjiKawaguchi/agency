import Foundation
import Testing

/// The pull requests without a team are worded in `AgencyModel` (`WithoutTeamReport`, `TeamEvaluationReport.withoutTeamNote`) and tested there;
/// the lines that draw them are in SwiftUI files, which no test on Linux compiles. A screen that never passes the store's report, or never draws
/// it, passes every other test, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The evaluation draws the pull requests without a team")
struct WithoutTeamScreenGuardTests {
    private static func source(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the screen passes the store's report, the content draws it after the teams, and a team draws its note")
    func drawn() throws {
        let screen = try Self.source("AgencyKit/Sources/AgencyUI/Evaluation/EvaluationScreen.swift")
        let content = try Self.source("AgencyKit/Sources/AgencyUI/Evaluation/EvaluationContent.swift")
        let team = try Self.source("AgencyKit/Sources/AgencyUI/Evaluation/TeamEvaluationView.swift")
        #expect(screen.contains("withoutTeam: store.withoutTeam"))
        #expect(content.contains("if let withoutTeam { WithoutTeamView(report: withoutTeam)"))
        #expect(team.contains("if let note = report.withoutTeamNote { Text(note)"))
    }
}
