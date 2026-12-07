@testable import AgencyModel
import Foundation
import Testing

/// The words of the readings on the goal tab are the web's, letter for letter, read from `web/src/i18n/ja/outcomes.ts` (`readings`, `movement`) and `ja/unitGoal.ts`.
@Suite("The words of the readings on the goal tab are the web's")
struct UnitReadingsWordsTieTests {
    private static func outcomes() -> [(key: String, args: [String], app: String)] {
        typealias O = Ja.Outcomes
        typealias R = Ja.Outcomes.Readings
        return [
            ("readings.title", [], R.title), ("readings.lead", [], R.lead), ("readings.team", ["L"], R.team("L")), ("readings.shipped", ["D"], R.shipped("D")),
            ("readings.aimedAt", ["K"], R.aimedAt("K")),
            ("readings.ready", ["B", "BD", "A", "AD"], O.ready(before: "B", beforeDay: "BD", after: "A", afterDay: "AD")),
            ("readings.correlation", [], O.correlation), ("readings.overlap", ["E"], O.overlap(["E"])),
            ("readings.states.notShipped", [], O.notShipped), ("readings.states.shipDateUnknown", [], O.shipDateUnknown),
            ("readings.states.noBaseline", ["D"], O.noBaseline(day: "D", windowDays: 90)), ("readings.states.tooEarly", ["D"], O.tooEarly(readableFrom: "D", settleDays: 14)),
            ("readings.states.noFollowUp", [], O.noFollowUp(windowDays: 90)), ("readings.states.tooFew", ["3", "5"], O.tooFew(points: 3, needs: 5)),
            ("readings.states.unknown", [], O.unreadable),
        ]
    }

    private static func unitGoal() -> [(key: String, args: [String], app: String)] {
        [("readingsUnread", [], Ja.UnitGoal.readingsUnread), ("readingsNone", [], Ja.UnitGoal.readingsNone)]
    }

    @Test("each word is the web's, read from the web's files")
    func same() throws {
        for (file, pairs) in [("outcomes", Self.outcomes()), ("unitGoal", Self.unitGoal())] {
            let differences = try WebWords.named(file).mismatches(pairs)
            #expect(differences.isEmpty, Comment(rawValue: "\(file):\n" + differences.joined(separator: "\n")))
        }
    }
}
