#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// WebKit compiles the page's list (a list it cannot compile is no list, and no view is made without one), and refuses the spelling that the first spike's run found it did not read: a filter with
/// an alternation.
@MainActor
@Suite("WebKit compiles the page's content blocker list")
struct PageRuleStoreTests {
    @Test("the list compiles")
    func compiles() async {
        #expect(await PageRuleStore.list() != nil)
    }

    @Test("a filter with an alternation does not compile, which is why each file has its own rule")
    func alternationDoesNotCompile() async {
        let list = #"[{"trigger":{"url-filter":".*"},"action":{"type":"block"}},{"trigger":{"url-filter":"^agency-page://relay/frame/page\\.(html|js)$"},"action":{"type":"ignore-previous-rules"}}]"#
        let compiled = try? await WKContentRuleListStore.default().compileContentRuleList(forIdentifier: "agency-page-rules-alternation", encodedContentRuleList: list)
        #expect(compiled == nil)
    }
}
#endif
