@testable import AgencyModel
import Foundation
import Testing

/// The 目標 tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitGoal.ts`. A word the web has that the app has not drawn yet is in `notBuilt`; a key in neither list fails.
@Suite("The goal tab's words are the web's")
struct UnitGoalWordsTieTests {
    private static func built() -> [(key: String, args: [String], app: String)] {
        [
            ("title", [], Ja.UnitGoal.title),
            ("scope", [], Ja.UnitGoal.scope),
            ("empty.title", [], Ja.UnitGoal.emptyTitle),
            ("empty.text", [], Ja.UnitGoal.emptyText),
            ("target", ["V", "D"], Ja.UnitGoal.target("V", "D")),
            ("noTarget", [], Ja.UnitGoal.noTarget),
            ("above", ["U", "V", "D"], Ja.UnitGoal.above("U", "V", "D")),
            ("aboutAbove", [], Ja.UnitGoal.aboutAbove),
            ("wholeOrg", [], Ja.UnitGoal.wholeOrg),
            ("numbersUnread", [], Ja.UnitGoal.numbersUnread),
        ]
    }

    /// The readings, the targets of the units below, and the labels for recording and listing numbers are not drawn yet.
    private static let notBuilt: Set<String> = ["readingsUnread", "readingsNone", "below", "recordNumber", "number"]

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let differences = try WebWords.named("unitGoal").mismatches(Self.built())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("every word the web has is built or listed as not built yet")
    func accountedFor() throws {
        let web = try WebWords.named("unitGoal")
        let known = Set(Self.built().map(\.key)).union(Self.notBuilt)
        let unnamed = web.entries.keys.filter { !known.contains($0) }.sorted()
        #expect(unnamed.isEmpty, Comment(rawValue: "not built and not listed: \(unnamed.joined(separator: ", "))"))
        let gone = Self.notBuilt.filter { web.entries[$0] == nil }.sorted()
        #expect(gone.isEmpty, Comment(rawValue: "listed as not built, and the web has no such word: \(gone.joined(separator: ", "))"))
    }
}
