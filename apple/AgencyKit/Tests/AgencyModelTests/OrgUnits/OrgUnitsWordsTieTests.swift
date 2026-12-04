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
            ("oldNode.title", [], W.oldNodeTitle),
            ("oldNode.text", [], W.oldNodeText),
        ]
    }

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("orgUnits")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("every word of the web's file is compared here or is the unit page's, so a new one is looked at when it is first written")
    func nothingUnseen() throws {
        let web = try WebWords.named("orgUnits")
        // The words of the unit page (`page.*`) are the page's own, compared where the page is (agency#1578).
        let page = Set(web.entries.keys.filter { $0.hasPrefix("page.") })
        let seen = Set(Self.pairs().map(\.key))
        // The select of orgs is the web's own: the apps ask the account's orgs in their own way.
        let webOnly: Set<String> = ["chooseOrg"]
        let unseen = Set(web.entries.keys).subtracting(seen).subtracting(page).subtracting(webOnly)
        #expect(unseen.isEmpty && seen.subtracting(Set(web.entries.keys)).isEmpty, "unseen: \(unseen.sorted()), gone from the web: \(seen.subtracting(Set(web.entries.keys)).sorted())")
    }
}
