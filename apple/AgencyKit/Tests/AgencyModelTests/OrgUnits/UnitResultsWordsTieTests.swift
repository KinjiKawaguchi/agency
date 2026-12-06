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
        ]
    }

    @Test("each word of the tab is the web's, read from the web's files")
    func same() throws {
        for (file, pairs) in [("unitResults", Self.unitResults()), ("outcomes", Self.outcomes())] {
            let web = try WebWords.named(file)
            for (key, args, app) in pairs {
                let word = try #require(web.text(key, args), "the web's \(file) has no \(key)")
                #expect(app == word, "\(file).\(key): the app says \(app), the web says \(word)")
            }
        }
    }

    @Test("every word of the web's results tab is compared here")
    func nothingUnseen() throws {
        let web = try WebWords.named("unitResults")
        let seen = Set(Self.unitResults().map(\.key))
        #expect(Set(web.entries.keys).subtracting(seen).isEmpty, "unseen: \(Set(web.entries.keys).subtracting(seen).sorted())")
        #expect(seen.subtracting(web.entries.keys).isEmpty, "gone from the web: \(seen.subtracting(web.entries.keys).sorted())")
    }
}
