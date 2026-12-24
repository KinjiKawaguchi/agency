@testable import AgencyModel
import Foundation
import Testing

/// The results tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitResults.ts` and the `outcomes` words it shares (`ja/outcomes.ts`).
@Suite("The results tab's words are the web's")
struct UnitResultsWordsTieTests {
    private static func unitResults() -> [(key: String, args: [String], app: String)] {
        [
            ("title", [], Ja.UnitResults.title),
            ("scope", [], Ja.UnitResults.scope),
            ("empty.title", [], Ja.UnitResults.emptyTitle),
            ("empty.text", [], Ja.UnitResults.emptyText),
            ("noNumber", [], Ja.UnitResults.noNumber),
        ]
    }

    private static func outcomes() -> [(key: String, args: [String], app: String)] {
        [
            ("noNumbers", [], Ja.Outcomes.noNumber),
            ("lastNumber", ["V", "D"], Ja.Outcomes.lastNumber("V", day: "D")),
            ("lastNumberIn", ["D"], Ja.Outcomes.lastEntered("D")),
            ("trend", ["L"], Ja.Outcomes.trend("L")),
            ("chartNoData", [], Ja.Outcomes.chartNoData),
            ("listed", [], Ja.Outcomes.listed),
            ("higher", [], Ja.Outcomes.higher),
            ("lower", [], Ja.Outcomes.lower),
            ("movement.rose", [], Ja.Outcomes.rose),
            ("movement.fell", [], Ja.Outcomes.fell),
            ("movement.unchanged", [], Ja.Outcomes.unchanged),
            ("movement.better", [], Ja.Outcomes.better),
            ("movement.worse", [], Ja.Outcomes.worse),
            ("movement.from", ["W", "C", "B", "D", "S"], Ja.Outcomes.movementFrom("W", size: "S", base: "B", day: "D")),
            ("movement.same", ["B", "D"], Ja.Outcomes.movementSame(base: "B", day: "D")),
        ]
    }

    @Test("each word of the tab is the web's, read from the web's files")
    func same() throws {
        for (file, pairs) in [("unitResults", Self.unitResults()), ("outcomes", Self.outcomes())] {
            let differences = try WebWords.named(file).mismatches(pairs)
            #expect(differences.isEmpty, Comment(rawValue: "\(file):\n" + differences.joined(separator: "\n")))
        }
    }
}
