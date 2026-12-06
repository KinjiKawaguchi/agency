@testable import AgencyModel
import Foundation
import Testing

/// The state tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitState.ts`; the words of the stream (`flow`, `status`, `live`) come with the slice that draws it,
/// and a new word of the web's does not fail here: the slice that draws it compares it.
@Suite("The state tab's words are the web's")
struct UnitStateWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitState.Agents
        return [
            ("title", [], Ja.UnitState.title),
            ("agents.title", [], W.title),
            ("agents.none", [], W.none),
            ("agents.unreadable", [], W.unreadable),
            ("agents.since", ["9:30"], W.since("9:30")),
        ]
    }

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("unitState")
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the word of a state is the one the Talk screen and the web say")
    func stateWords() {
        let web = ["working": "作業中", "idle": "待機中", "away": "起動していません"]
        #expect(Ja.UnitState.state(.working) == Ja.Talk.state("working") && Ja.UnitState.state(.working) == web["working"])
        #expect(Ja.UnitState.state(.idle) == Ja.Talk.state("idle") && Ja.UnitState.state(.idle) == web["idle"])
        #expect(Ja.UnitState.state(.away) == Ja.Talk.state("away") && Ja.UnitState.state(.away) == web["away"])
    }

    @Test("the clock is the hour and the minutes, without a date")
    func clock() {
        let date = Date(timeIntervalSince1970: 1_796_202_600)
        #expect(JaFormat.clock(date, in: TimeZone(identifier: "Asia/Tokyo")!) == "18:10")
    }
}
