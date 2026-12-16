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

    @Test("a page's characters are the author's: a tab, a newline and a carriage return stay in the html, and nothing is made of it but the string")
    func htmlUntouched() throws {
        let html = "<!doctype html>\r\n<p>\ttab, <b>bold</b> & more</p>\n"
        #expect(try explanation(page: page(html: html)).page?.html == html)
    }

    @Test("a hidden character in the html, or in the fallback, is no page: the app holds nothing the node refuses")
    func hiddenIsNone() throws {
        #expect(try explanation(page: page(html: "<p>a\u{202E}b</p>")).page == nil)
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: "one\ntwo\u{202E}")).page == nil)
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: "one\r\ntwo")).page == nil, "a fallback keeps a newline only")
        #expect(try explanation(page: page(html: "<p>a</p>", fallback: "one\ntwo")).page?.fallback == "one\ntwo")
    }

    private struct Vectors: Decodable {
        struct Limits: Decodable { let html: Int; let fallback: Int }
        struct Text: Decodable {
            let value: String
            init(from decoder: any Decoder) throws {
                if let plain = try? decoder.singleValueContainer().decode(String.self) { value = plain; return }
                struct Repeated: Decodable { let `repeat`: String; let times: Int }
                let repeated = try Repeated(from: decoder)
                value = String(repeating: repeated.repeat, count: repeated.times)
            }
        }
        struct Case: Decodable { let name: String; let html: Text; let fallback: Text; let page: Bool }
        let limits: Limits
        let cases: [Case]
    }

    private func vectors(from file: String = #filePath) throws -> Vectors {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return try JSONDecoder().decode(Vectors.self, from: Data(contentsOf: url.appendingPathComponent("testdata/request-page-limits.json")))
    }

    @Test("the limits are the node's: the shared vectors hold the same numbers")
    func limitsAreTheNodes() throws {
        let limits = try vectors().limits
        #expect(limits.html == Explanation.Page.maxHTML && limits.fallback == Explanation.Page.maxFallback)
    }

    @Test("every shared vector: a page is held exactly when the node takes it")
    func sharedVectors() throws {
        let cases = try vectors().cases
        #expect(cases.count > 40 && cases.contains { $0.page } && cases.contains { !$0.page })
        for vector in cases {
            let read = try explanation(page: ["html": vector.html.value, "fallback": vector.fallback.value]).page
            #expect((read != nil) == vector.page, "\(vector.name)")
            if let read { #expect(read.html == vector.html.value && read.fallback == vector.fallback.value, "\(vector.name): kept as written") }
        }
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
