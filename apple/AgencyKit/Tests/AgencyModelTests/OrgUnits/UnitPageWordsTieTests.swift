@testable import AgencyModel
import Foundation
import Testing

/// The unit page's words are the web's, letter for letter, read from `web/src/i18n/ja/orgUnits.ts` (`page`): a change on either side fails here, and a word the web adds to the
/// page that the app does not draw yet does not fail here: the part that draws it compares it.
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
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the wide page prompts the viewer to choose a team")
    func choose() {
        #expect(Ja.OrgUnits.Page.choose == "チームを選んでください。")
    }

    @Test("the tabs are named in the order the page draws them")
    func order() {
        #expect(UnitTab.allCases.map(\.title) == ["状態", "タスク", "予算", "目標", "成果"])
    }
}
