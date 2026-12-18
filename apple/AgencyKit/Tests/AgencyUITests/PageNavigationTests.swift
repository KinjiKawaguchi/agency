import Foundation
import Testing
@testable import AgencyUI

/// The navigations of a page's web view that are allowed (agency#4111): the relay's page once, the page's frame once after it, and nothing else, in any order.
@Suite("A page's web view navigates twice: the relay, then the page's frame")
struct PageNavigationTests {
    static let relay = PageRelayFiles.pageAddress
    static let frame = PageNavigation.frameAddress

    @Test("the relay's page, then the frame, are allowed once each")
    func theTwoLoads() {
        let first = PageNavigation().deciding(address: Self.relay, isMainFrame: true)
        #expect(first.isAllowed)
        let second = first.next.deciding(address: Self.frame, isMainFrame: false)
        #expect(second.isAllowed)
        #expect(!second.next.deciding(address: Self.frame, isMainFrame: false).isAllowed, "the frame loads once")
        #expect(!second.next.deciding(address: Self.relay, isMainFrame: true).isAllowed, "the relay loads once")
    }

    /// Each is refused from the start state and after both loads.
    static let refused: [(address: String?, isMainFrame: Bool)] = [
        (nil, true), (nil, false), ("", true), ("about:blank", true), ("about:blank", false), ("about:srcdoc", true), (relay, false), ("data:text/html,x", true), ("data:text/html,x", false),
        ("blob:agency-page://relay/x", true), ("https://example.com/", true), ("https://example.com/", false), ("http://localhost:4111/", true), ("file:///etc/hosts", true),
        ("javascript:alert(1)", true), ("javascript:alert(1)", false), ("agency-page://relay/frame/page.js", true), ("agency-page://relay/frame/page.html?x=1", true),
        ("agency-page://relay/frame/page.html#x", true), ("agency-page://relay/frame/page.html/", true), ("AGENCY-PAGE://relay/frame/page.html", true), (relay + " ", true),
        ("about:srcdoc#x", false), ("about:srcdoc ", false),
    ]

    @Test("every other address is refused from the start, and after both loads")
    func everythingElse() {
        let start = PageNavigation()
        let relayLoaded = start.deciding(address: Self.relay, isMainFrame: true).next
        let both = relayLoaded.deciding(address: Self.frame, isMainFrame: false).next
        for (address, isMainFrame) in Self.refused {
            #expect(!start.deciding(address: address, isMainFrame: isMainFrame).isAllowed, "start: \(address ?? "nil") \(isMainFrame)")
            #expect(!both.deciding(address: address, isMainFrame: isMainFrame).isAllowed, "after both: \(address ?? "nil") \(isMainFrame)")
        }
    }

    @Test("the frame is not allowed before the relay, and a refusal changes nothing")
    func order() {
        let start = PageNavigation()
        #expect(!start.deciding(address: Self.frame, isMainFrame: false).isAllowed)
        #expect(start.deciding(address: Self.frame, isMainFrame: false).next == start)
        let afterRefused = start.deciding(address: "https://example.com/", isMainFrame: true).next
        #expect(afterRefused == start && afterRefused.deciding(address: Self.relay, isMainFrame: true).isAllowed, "a refused navigation does not use up the relay's load")
    }
}
