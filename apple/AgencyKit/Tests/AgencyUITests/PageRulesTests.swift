import Foundation
import Testing
@testable import AgencyUI

/// The content blocker's list for a page that runs its scripts lets through the relay's two files, `data:` and `blob:`, and blocks every other load (agency#4111). WebKit compiling it is
/// `PageRuleStoreTests`.
@Suite("The page's content blocker list blocks everything but the relay's two files, data and blob")
struct PageRulesTests {
    @Test("each address is let through or blocked as it must be, and the list is one WebKit can compile")
    func rules() {
        #expect(PageRulesCases.failures(rules: PageRules.rules, json: PageRules.json) == [])
    }

    @Test("a file of the relay has a rule of its own, spelled with its dot escaped")
    func filters() {
        #expect(PageRules.filter(forPath: "/frame/page.js") == #"^agency-page://relay/frame/page\.js$"#)
        #expect(PageRules.filter(forPath: "/frame/page.html") == #"^agency-page://relay/frame/page\.html$"#)
        #expect(PageRules.rules.map(\.trigger.filter).contains(#"^agency-page://relay/frame/page\.js$"#))
    }
}
