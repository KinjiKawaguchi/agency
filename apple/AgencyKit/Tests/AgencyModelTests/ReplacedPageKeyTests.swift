@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The block that draws a request's page is keyed by the page's content (agency#4111): a host is made for one page, so a page that replaces another must make another block.
@Suite("A replaced page is another page, and the same page read again is the same")
struct ReplacedPageKeyTests {
    private func page(html: String = "<p>chart</p>", fallback: String = "What the chart shows.") throws -> Explanation.Page {
        let json = try JSONSerialization.data(withJSONObject: ["html": html, "fallback": fallback])
        return try JSONDecoder().decode(Explanation.Page.self, from: json)
    }

    @Test("the key of a page is its content: the same page is the same key, a different page or fallback another")
    func content() throws {
        let page = try page()
        #expect(PageKey(page) == PageKey(try self.page()), "the same page read again keeps its host")
        #expect(PageKey(page) != PageKey(try self.page(html: "<p>other chart</p>")), "another page makes another host")
        #expect(PageKey(page) != PageKey(try self.page(fallback: "What the other chart shows.")), "the words in its place belong to it")
        #expect(PageKey(page).hashValue == PageKey(try self.page()).hashValue)
    }

    @Test("the end of the page and the start of its fallback cannot be moved: the key is not of the two texts run together")
    func boundary() throws {
        #expect(PageKey(try page(html: "ab", fallback: "c")) != PageKey(try page(html: "a", fallback: "bc")))
        #expect(PageKey(try page(html: "a", fallback: "b")) != PageKey(try page(html: "b", fallback: "a")))
    }

    @Test("a page of the most size is told from one that differs in its last character")
    func largePage() throws {
        let most = String(repeating: "<p>chart</p>", count: 16_000) // 192,000 characters, within the 200,000 a page may have
        #expect(PageKey(try page(html: most)) == PageKey(try page(html: most)))
        #expect(PageKey(try page(html: most)) != PageKey(try page(html: most + "x")))
        #expect(PageKey(try page(html: most + "x")) != PageKey(try page(html: most + "y")))
    }

    @Test("a page that differs by one character is another page")
    func oneCharacter() throws {
        #expect(PageKey(try page(html: "<p>a</p>")) != PageKey(try page(html: "<p>b</p>")))
        #expect(PageKey(try page(html: "<p>a</p>")) != PageKey(try page(html: "<p>a</p> ")))
    }
}
