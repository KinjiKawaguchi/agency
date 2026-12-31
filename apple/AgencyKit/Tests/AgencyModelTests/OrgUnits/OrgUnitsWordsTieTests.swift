@testable import AgencyModel
import Foundation
import Testing

/// The unit tree's words are the web's, letter for letter, read from `web/src/i18n/ja/orgUnits.ts`: a change on either side fails here, and a word the web adds
/// that the app does not draw yet does not fail here: the part that draws it compares it.
@Suite("The unit tree's words are the web's")
struct OrgUnitsWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.OrgUnits
        return [
            ("title", [], W.title),
            ("treeLabel", [], W.treeLabel),
            ("above", [], W.above),
            ("moreAbove", ["4"], W.moreAbove(4)),
            ("showMore", ["20", "280"], W.showMore(20, rest: 280)),
            ("fold", ["Sales"], W.fold("Sales")),
            ("unfold", ["Sales"], W.unfold("Sales")),
            ("level", ["5"], W.level(5)),
            ("loading", [], W.loading),
            ("empty.title", [], W.emptyTitle),
            ("empty.text", [], W.emptyText),
            ("what", [], W.what),
            ("oldNode.title", [], W.oldNodeTitle),
            ("oldNode.text", [], W.oldNodeText),
            ("notJoined", [], W.notJoined),
            ("seatLabel", ["Frank"], W.seatLabel("Frank")),
        ]
    }

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("orgUnits")
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the chart totals distinguish teams, members and seats")
    func totals() {
        #expect(Ja.OrgUnits.count(units: 3, members: 12) == "チーム 3 つ、メンバー 12 人")
        #expect(Ja.OrgUnits.seatsCount(3) == "未参加 3")
    }
}
