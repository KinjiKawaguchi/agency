@testable import AgencyModel
import Foundation
import Testing

/// The unit tree's words are the web's, letter for letter, read from `web/src/i18n/ja/orgUnits.ts`: a change on either side fails here, and a word the web adds
/// fails here until it is compared or named.
@Suite("The unit tree's words are the web's")
struct OrgUnitsWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.OrgUnits
        return [
            ("title", [], W.title),
            ("treeLabel", [], W.treeLabel),
            ("count", ["3", "12"], W.count(units: 3, members: 12)),
            ("above", [], W.above),
            ("moreAbove", ["4"], W.moreAbove(4)),
            ("showMore", ["20", "280"], W.showMore(20, rest: 280)),
            ("fold", ["Sales"], W.fold("Sales")),
            ("unfold", ["Sales"], W.unfold("Sales")),
            ("level", ["5"], W.level(5)),
            ("head", [], W.head),
            ("also", [], W.also),
            ("loading", [], W.loading),
            ("empty.title", [], W.emptyTitle),
            ("empty.text", [], W.emptyText),
            ("what", [], W.what),
        ]
    }

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("orgUnits")
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

}
