@testable import AgencyModel
import Foundation
import Testing

/// The state tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitState.ts`; the words of the stream (`flow`, `status`, `live`) come with the slice that draws it,
/// and a new word of the web's fails here until it is compared or named as that slice's.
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

    private static let ofTheStream = ["flow.", "status.", "live"]
    /// The words of the web's progress of the org (the top unit's numbers): the Apple app draws no such section yet, and the one that draws it compares them here.
    private static let notInTheAppYet = ["progress."]

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("unitState")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("every word of the web's tab is compared here, or is the stream's")
    func nothingUnseen() throws {
        let web = try WebWords.named("unitState")
        let seen = Set(Self.pairs().map(\.key))
        let unseen = web.entries.keys.filter { key in !seen.contains(key) && !(Self.ofTheStream + Self.notInTheAppYet).contains { key.hasPrefix($0) } }
        #expect(unseen.isEmpty, "unseen: \(unseen.sorted())")
        #expect(seen.subtracting(web.entries.keys).isEmpty, "gone from the web: \(seen.subtracting(web.entries.keys).sorted())")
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
