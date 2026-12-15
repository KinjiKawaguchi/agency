@testable import AgencyAPI
import Foundation
import Testing

@Suite("A request's page, as the node serves it")
struct ExplanationPageWireTests {
    /// The request of `testdata/request-page.sample.json`, which the Rust tests and the web client read too, as a dictionary.
    private func sample(from file: String = #filePath) throws -> [String: Any] {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        let data = try Data(contentsOf: url.appendingPathComponent("testdata/request-page.sample.json"))
        return try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    /// The explanation of the sample with its `page` replaced by `page`, or taken out when `page` is `nil`.
    private func explanation(page: Any?) throws -> Explanation {
        var json = try sample()
        var explanation = try #require(json["explanation"] as? [String: Any])
        explanation["page"] = page
        json["explanation"] = explanation
        let request = try JSONDecoder().decode(Request.self, from: JSONSerialization.data(withJSONObject: json))
        return try #require(request.explanation)
    }

    private func page(html: String, fallback: String = "A card.") -> [String: Any] { ["html": html, "fallback": fallback] }

    @Test("the shared sample's page is read as written, with the request's other parts beside it")
    func sampleRead() throws {
        let request = try JSONDecoder().decode(Request.self, from: JSONSerialization.data(withJSONObject: try sample()))
        let explanation = try #require(request.explanation)
        let page = try #require(explanation.page)
        #expect(page.html.hasPrefix("<!doctype html>") && page.html.contains("\n"), "the page keeps its newlines and every character")
        #expect(page.fallback.hasPrefix("A line chart of weekly sign-ins"))
        #expect(!explanation.summary.isEmpty)
    }

    @Test("a request without a page has none, and a null page is none")
    func absent() throws {
        #expect(try explanation(page: nil).page == nil)
        #expect(try explanation(page: NSNull()).page == nil)
    }

    @Test("a page's characters are the author's: tabs, newlines and a right-to-left mark stay in the html")
    func htmlUntouched() throws {
        let html = "<!doctype html>\n<p>\ttab, <b>bold</b> & more\u{202E}</p>"
        #expect(try explanation(page: page(html: html)).page?.html == html)
    }

    @Test("the fallback is shown as text: a newline stays and a hidden character is replaced")
    func fallbackShown() throws {
        let fallback = try #require(try explanation(page: page(html: "<p>a</p>", fallback: "one\ntwo\u{202E}")).page?.fallback)
        #expect(fallback.hasPrefix("one\ntwo") && !fallback.contains("\u{202E}"), "the fallback: \(fallback.debugDescription)")
    }

    @Test("a page of exactly 200,000 characters is read, and one character more is none; the explanation stays")
    func htmlLimit() throws {
        #expect(try explanation(page: page(html: String(repeating: "x", count: 200_000))).page != nil)
        let kept = try explanation(page: nil)
        let over = try explanation(page: page(html: String(repeating: "x", count: 200_001)))
        #expect(over.page == nil && !over.summary.isEmpty && over.summary == kept.summary && over.parts == kept.parts, "the request keeps what it says")
    }

    @Test("a fallback of exactly 2,000 characters is read, and one character more is none")
    func fallbackLimit() throws {
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: String(repeating: "x", count: 2_000))).page != nil)
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: String(repeating: "x", count: 2_001))).page == nil)
    }

    @Test("characters are counted as the node counts them, by Unicode scalar: a letter with an accent is two")
    func scalarsAreCounted() throws {
        let accented = "e\u{301}"
        #expect(try explanation(page: page(html: String(repeating: accented, count: 100_000))).page != nil, "200,000 scalars")
        #expect(try explanation(page: page(html: String(repeating: accented, count: 100_001))).page == nil, "200,002 scalars, though only 100,001 characters")
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: String(repeating: accented, count: 1_000))).page != nil, "a fallback of 2,000 scalars")
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: String(repeating: accented, count: 1_001))).page == nil, "a fallback of 2,002 scalars, though only 1,001 characters")
    }

    @Test("a page with no text, or a fallback with none, is no page")
    func emptyIsNone() throws {
        #expect(try explanation(page: page(html: " \n\t ")).page == nil)
        #expect(try explanation(page: page(html: "")).page == nil)
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: " \n ")).page == nil)
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: "")).page == nil)
    }

    @Test("a page that is not a page of this shape is none, and the rest of the explanation is read")
    func malformedIsNone() throws {
        let kept = try explanation(page: nil)
        for broken: Any in ["a string", 7, [1, 2], ["html": "<p>a</p>"], ["fallback": "f"], ["html": 5, "fallback": "f"], ["html": "<p>a</p>", "fallback": ["x"]]] {
            let read = try explanation(page: broken)
            #expect(read.page == nil, "\(broken)")
            #expect(read.summary == kept.summary && read.parts == kept.parts, "the rest stays for \(broken)")
        }
    }
}
