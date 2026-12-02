@testable import AgencyModel
import Foundation
import Testing

/// The unit page's words are the web's, letter for letter, read from `web/src/i18n/ja/orgUnits.ts` (`page`): a change on either side fails here, and a word the web adds to the
/// page fails here until it is compared.
@Suite("The unit page's words are the web's")
struct UnitPageWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.OrgUnits.Page
        return [
            ("page.tabsLabel", ["Sales"], W.tabsLabel("Sales")),
            ("page.back", [], W.back),
            ("page.head", ["Alice"], W.head("Alice")),
            ("page.notFound.title", [], W.notFoundTitle),
            ("page.notFound.text", [], W.notFoundText),
            ("page.choose", [], W.choose),
            ("page.tabs.state", [], UnitTab.state.title),
            ("page.tabs.tasks", [], UnitTab.tasks.title),
            ("page.tabs.budget", [], UnitTab.budget.title),
            ("page.tabs.goal", [], UnitTab.goal.title),
            ("page.tabs.results", [], UnitTab.results.title),
        ]
    }

    @Test("each word of the page is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("orgUnits")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("every word of the web's page is compared here, so a new one is looked at when it is first written")
    func nothingUnseen() throws {
        let web = try WebWords.named("orgUnits")
        let page = Set(web.entries.keys.filter { $0.hasPrefix("page.") })
        let seen = Set(Self.pairs().map(\.key))
        #expect(page == seen, "unseen: \(page.subtracting(seen).sorted()), gone from the web: \(seen.subtracting(page).sorted())")
    }

    @Test("the tabs are named in the order the page draws them")
    func order() {
        #expect(UnitTab.allCases.map(\.title) == ["状態", "タスク", "予算", "目標", "成果"])
    }
}
