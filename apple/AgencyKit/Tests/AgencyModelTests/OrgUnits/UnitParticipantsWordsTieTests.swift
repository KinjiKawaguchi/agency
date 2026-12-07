@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The participants' words are the web's, letter for letter, read from `web/src/i18n/ja/unitParticipants.ts`; the words of the person page (`person.`) come with that page, and a new word
/// of the web's fails here until it is compared or named as that page's. A failed team says what the web's `overview.loadFailed` says, from the words the desk already has.
@Suite("The participants' words are the web's")
struct UnitParticipantsWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitParticipants
        return [
            ("title", [], W.title),
            ("none", [], W.none),
            ("lanes.needs-you", [], W.lane(.needsYou)),
            ("lanes.working", [], W.lane(.working)),
            ("lanes.waiting", [], W.lane(.waiting)),
            ("lanes.idle", [], W.lane(.idle)),
            ("lanes.away", [], W.lane(.away)),
            ("since", ["9:30"], W.since("9:30")),
            ("summary", ["2", "5"], W.summary(working: 2, total: 5)),
            ("waitingOnYou", ["3"], W.waitingOnYou(3)),
            ("blocked.title", [], W.Blocked.title),
            ("blocked.reasons.needsDecision", [], W.Blocked.reason(.needsDecision) ?? ""),
            ("blocked.reasons.external", [], W.Blocked.reason(.external) ?? ""),
            ("blocked.reasons.waitingOnPrevious", [], W.Blocked.reason(.waitingOnPrevious) ?? ""),
            ("blocked.reasons.timeOrEquipment", [], W.Blocked.reason(.timeOrEquipment) ?? ""),
            ("blocked.since", ["Dec 1"], W.Blocked.since("Dec 1")),
            ("blocked.unassigned", [], W.Blocked.unassigned),
            ("blocked.more", ["4"], W.Blocked.more(4)),
        ]
    }

    private static let ofThePersonPage = ["person."]

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("unitParticipants")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("every word of the web's tab is compared here, or is the person page's")
    func nothingUnseen() throws {
        let web = try WebWords.named("unitParticipants")
        let seen = Set(Self.pairs().map(\.key))
        let unseen = web.entries.keys.filter { key in !seen.contains(key) && !Self.ofThePersonPage.contains { key.hasPrefix($0) } }
        #expect(unseen.isEmpty, "unseen: \(unseen.sorted())")
        #expect(seen.subtracting(web.entries.keys).isEmpty, "gone from the web: \(seen.subtracting(web.entries.keys).sorted())")
    }

    @Test("a reason a newer node names is not worded")
    func unknownReason() {
        #expect(Ja.UnitParticipants.Blocked.reason(.unknown) == nil)
    }

    @Test("a team that could not be read says what the web's team line says, from the words of the desk")
    func failedTeam() throws {
        let web = try WebWords.named("overview")
        let word = try #require(web.text("loadFailed", ["理由"]), "the web has no overview.loadFailed")
        #expect(Ja.Loading.couldNotLoad(Ja.UnitParticipants.thisTeam, why: "理由") == word)
    }
}
