@testable import AgencyAPI
import Foundation
import Testing

@Suite("A request's explanation, as the node serves it")
struct ExplanationWireTests {
    /// The request of `testdata/request-explanation.sample.json`, which the Rust tests and the web client read too, as a dictionary.
    private func sample(from file: String = #filePath) throws -> [String: Any] {
        // Tests/AgencyAPITests/<file>: five levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        let data = try Data(contentsOf: url.appendingPathComponent("testdata/request-explanation.sample.json"))
        return try JSONSerialization.jsonObject(with: data) as! [String: Any]
    }

    private func request(_ json: [String: Any]) throws -> Request {
        try JSONDecoder().decode(Request.self, from: JSONSerialization.data(withJSONObject: json))
    }

    private func with(_ change: (inout [String: Any]) -> Void) throws -> Request {
        var json = try sample()
        change(&json)
        return try request(json)
    }

    private func explanation(_ change: (inout [String: Any]) -> Void) throws -> Request {
        try with { json in
            var explanation = json["explanation"] as! [String: Any]
            change(&explanation)
            json["explanation"] = explanation
        }
    }

    @Test("the shared sample is read: the summary, the background with its terms, and the seven kinds of part in order")
    func sampleRead() throws {
        let explanation = try #require(try request(try sample()).explanation)
        #expect(explanation.summary == "Decide whether a second frontend agent works on the web client for two weeks.")
        #expect(explanation.background.about.hasPrefix("The web client epic") && explanation.background.whyNow.hasPrefix("The forecast"))
        #expect(explanation.background.ifNobodyDecides.hasPrefix("The epic ends") && explanation.background.terms.map(\.term) == ["forecast"])
        #expect(!explanation.background.isEmpty)
        #expect(explanation.parts.count == 7)
        guard case .text(nil, let text, _) = explanation.parts[0] else { Issue.record("part 0 is not a text"); return }
        #expect(text.hasPrefix("One more agent costs usage"))
        guard case .delta(let deltaTitle, let rows) = explanation.parts[1] else { Issue.record("part 1 is not a delta"); return }
        #expect(deltaTitle == "If a second agent is added" && rows.map(\.effect) == [.better, .worse, nil])
        #expect(rows.map(\.label) == ["Epic done", "Weekly usage", "Open pull requests"] && rows[0].from == "Dec 1" && rows[0].to == "Nov 27")
        guard case .table(_, let columns, let tableRows, let recommended, _) = explanation.parts[2] else { Issue.record("part 2 is not a table"); return }
        #expect(columns == ["", "Approve", "Reject"] && tableRows.count == 2 && tableRows[0] == ["Epic done", "Nov 27", "Dec 1"] && recommended == 1)
        guard case .bars(_, let items, let decimals, let max, let unit) = explanation.parts[3] else { Issue.record("part 3 is not bars"); return }
        #expect(items.map(\.value) == [612, 655, 701, 698] && decimals == 1 && max == 1000 && unit == "%")
        guard case .checklist(_, let checks) = explanation.parts[4] else { Issue.record("part 4 is not a checklist"); return }
        #expect(checks.map(\.done) == [true, false])
        guard case .caution(let caution) = explanation.parts[5], case .source(let source) = explanation.parts[6] else { Issue.record("parts 5 and 6 are a caution and a source"); return }
        #expect(caution.hasPrefix("The usage limit") && source.hasPrefix("The board's forecast"))
    }

    @Test("a background with no terms is read: they are an optional member, and none is none")
    func termsAreOptional() throws {
        let request = try explanation { explanation in
            var background = explanation["background"] as! [String: Any]
            background["terms"] = nil
            explanation["background"] = background
        }
        #expect(request.explanation?.background.terms.isEmpty == true && request.explanation?.background.about.isEmpty == false)
    }

    @Test("a request with no explanation is what it was, and keeps its context")
    func absent() throws {
        let request = try with { $0["explanation"] = nil }
        #expect(request.explanation == nil && request.context.hasPrefix("Decide whether"))
    }

    @Test("a part of a type this release does not know is left out and the rest stays")
    func unknownPart() throws {
        let request = try explanation { explanation in
            var parts = explanation["parts"] as! [[String: Any]]
            parts.insert(["type": "gauge", "value": 3], at: 1)
            explanation["parts"] = parts
        }
        let explanation = try #require(request.explanation)
        #expect(explanation.parts.count == 7, "the gauge is not drawn, the seven that are known are")
    }

    @Test("an explanation that does not parse is left out and the request stays: a part of a known type that lacks a member, a part with no type, a float where an integer goes")
    func notParsing() throws {
        let lacks = try explanation { explanation in explanation["parts"] = [["type": "delta", "title": "No rows"]] }
        #expect(lacks.explanation == nil && lacks.title == "Add a second frontend agent" && lacks.options.count == 2)
        let noType = try explanation { $0["parts"] = [["text": "x"]] }
        #expect(noType.explanation == nil)
        let float = try explanation { $0["parts"] = [["type": "bars", "items": [["label": "a", "value": 6.5]]]] }
        #expect(float.explanation == nil)
        let noSummary = try explanation { $0["summary"] = nil }
        #expect(noSummary.explanation == nil)
        let notAnObject = try with { $0["explanation"] = "just words" }
        #expect(notAnObject.explanation == nil && notAnObject.id == "r-20261124-113000-c3d4")
    }

    @Test("a word of a delta row's effect that this release does not know is read as absent, and a member it does not know is ignored")
    func lenient() throws {
        let request = try explanation { explanation in
            explanation["flavour"] = "new"
            explanation["parts"] = [["type": "delta", "rows": [["label": "a", "from": "1", "to": "2", "effect": "neutral"], ["label": "b", "from": "1", "to": "2", "effect": "better"]]]]
        }
        guard case .delta(_, let rows)? = request.explanation?.parts.first else { Issue.record("no delta"); return }
        #expect(rows.map(\.effect) == [nil, .better])
    }

    @Test("a bar with a negative value refuses the explanation and the request stays: the protocol allows no negative value, and zero is a value")
    func negativeBar() throws {
        for value in [-1, -5, -1_000_000] {
            let request = try explanation { $0["parts"] = [["type": "bars", "items": [["label": "a", "value": 5], ["label": "b", "value": value]]]] }
            #expect(request.explanation == nil && request.title == "Add a second frontend agent" && request.options.count == 2, "\(value)")
        }
        let zero = try explanation { $0["parts"] = [["type": "bars", "items": [["label": "a", "value": 0]]]] }
        guard case .bars(_, let items, _, _, _)? = zero.explanation?.parts.first else { Issue.record("no bars"); return }
        #expect(items.map(\.value) == [0])
    }

    @Test("bars with nothing but their items have no decimals, no maximum and no unit, and a value above the maximum is read as it is")
    func barsDefaults() throws {
        let request = try explanation { $0["parts"] = [["type": "bars", "items": [["label": "a", "value": 5], ["label": "b", "value": 2000]], "max": 1000]] }
        guard case .bars(nil, let items, let decimals, let max, let unit)? = request.explanation?.parts.first else { Issue.record("no bars"); return }
        #expect(items.map(\.value) == [5, 2000] && decimals == 0 && max == 1000 && unit == nil)
        let plain = try explanation { $0["parts"] = [["type": "bars", "items": [["label": "a", "value": 5]]]] }
        guard case .bars(_, _, let none, let noMax, nil)? = plain.explanation?.parts.first else { Issue.record("no bars"); return }
        #expect(none == 0 && noMax == nil)
    }

    @Test("a hidden character in the author's text is shown as a question mark, whatever the part")
    func hiddenCharacters() throws {
        let request = try explanation { explanation in
            explanation["summary"] = "Decide\u{202E} this"
            explanation["parts"] = [["type": "caution", "text": "Mind\u{200B}the\u{202E}gap"], ["type": "source", "text": "A\u{202E}B"]]
        }
        let explanation = try #require(request.explanation)
        #expect(explanation.summary == "Decide? this")
        guard case .caution(let caution) = explanation.parts[0], case .source(let source) = explanation.parts[1] else { Issue.record("shape"); return }
        #expect(!caution.contains("\u{202E}") && !caution.contains("\u{200B}") && source == "A?B")
    }

    @Test("empty texts are empty and the background says it has nothing to draw only when all of it is: one text, or only the terms, is something to draw")
    func empty() throws {
        func background(_ values: [String: Any]) throws -> Explanation.Background {
            let request = try explanation { explanation in
                explanation["background"] = ["about": "", "whyNow": "", "ifNobodyDecides": "", "terms": []].merging(values) { _, new in new }
                explanation["parts"] = []
            }
            return try #require(request.explanation).background
        }
        #expect(try background([:]).isEmpty)
        #expect(try !background(["about": "What it is."]).isEmpty)
        #expect(try !background(["whyNow": "Because."]).isEmpty)
        #expect(try !background(["ifNobodyDecides": "Nothing moves."]).isEmpty)
        #expect(try !background(["terms": [["term": "t", "meaning": "m"]]]).isEmpty)
        let request = try explanation { $0["parts"] = [] }
        #expect(try #require(request.explanation).parts.isEmpty)
    }

    @Test("a line break is allowed in a text, a caution and the background's three texts, and anywhere else it is shown as a question mark")
    func lineBreaks() throws {
        let request = try explanation { explanation in
            explanation["summary"] = "One\nTwo"
            explanation["background"] = ["about": "A\nB", "whyNow": "C\nD", "ifNobodyDecides": "E\nF", "terms": [["term": "t\nu", "meaning": "m\nn"]]]
            explanation["parts"] = [["type": "text", "text": "x\ny"], ["type": "caution", "text": "p\nq"], ["type": "source", "text": "s\nt"]]
        }
        let explanation = try #require(request.explanation)
        #expect(explanation.summary == "One?Two")
        #expect(explanation.background.about == "A\nB" && explanation.background.whyNow == "C\nD" && explanation.background.ifNobodyDecides == "E\nF")
        #expect(explanation.background.terms.first?.term == "t?u" && explanation.background.terms.first?.meaning == "m?n")
        guard case .text(_, let text, _) = explanation.parts[0], case .caution(let caution) = explanation.parts[1], case .source(let source) = explanation.parts[2] else { Issue.record("shape"); return }
        #expect(text == "x\ny" && caution == "p\nq" && source == "s?t")
    }

    @Test("a team's view with one request whose explanation does not parse keeps the team and its other requests")
    func oneRequestNeverHidesATeam() throws {
        var bad = try sample()
        bad["explanation"] = ["summary": 3]
        let good = try sample()
        var goodTwo = good
        goodTwo["id"] = "r-2"
        let requests = try [bad, goodTwo].map { try JSONSerialization.data(withJSONObject: $0) }.map { try JSONDecoder().decode(Request.self, from: $0) }
        #expect(requests[0].explanation == nil && requests[1].explanation != nil)
    }

    // MARK: A mock

    private func mockSample(from file: String = #filePath) throws -> [String: Any] {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        return try JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("testdata/request-mock.sample.json"))) as! [String: Any]
    }

    private func mocks(_ pages: [(title: String, html: String, fallback: String)]) throws -> Explanation {
        var json = try mockSample()
        var explanation = json["explanation"] as! [String: Any]
        explanation["parts"] = pages.map { ["type": "mock", "title": $0.title, "html": $0.html, "fallback": $0.fallback] }
        json["explanation"] = explanation
        return try #require(try request(json).explanation)
    }

    @Test("the shared mock sample is read: two mocks with their pages as written, then a caution")
    func mockSampleRead() throws {
        let explanation = try #require(try request(try mockSample()).explanation)
        #expect(explanation.parts.count == 3)
        guard case .mock(let title, let html, let fallback) = explanation.parts[0], case .mock(let second, _, _) = explanation.parts[1] else { Issue.record("parts 0 and 1 are mocks"); return }
        #expect(title == "Layout A: email first" && second == "Layout B: passkey first")
        #expect(html.hasPrefix("<!doctype html>\n<html>") && html.contains("\n.card { max-width: 320px;") && html.contains("data:image/png;base64,"), "the page keeps its newlines and every character")
        #expect(fallback.hasPrefix("A card with the email field"))
        guard case .caution = explanation.parts[2] else { Issue.record("part 2 is a caution"); return }
    }

    @Test("a page's characters are the author's: tabs and newlines stay, and nothing is made of it but the string")
    func pageIsUntouched() throws {
        let page = "<!doctype html>\n<p>\ttab, <b>bold</b> & more\u{202E}</p>"
        let explanation = try mocks([("T", page, "F")])
        guard case .mock(_, let html, _) = explanation.parts[0] else { Issue.record("a mock"); return }
        #expect(html == page)
    }

    @Test("a third mock, an empty page and a page past 60,000 characters are drawn as their fallbacks, in a text part of the same title")
    func limits() throws {
        let explanation = try mocks([("A", "<p>a</p>", "fa"), ("B", "<p>b</p>", "fb"), ("C", "<p>c</p>", "fc"), ("D", " \n ", "fd"), ("E", String(repeating: "x", count: 60_001), "fe"), ("F", String(repeating: "x", count: 60_000), "ff")])
        func kind(_ part: Explanation.Part) -> String {
            switch part {
            case .mock(let title, _, _): "mock \(title)"
            case .text(let title, let text, _): "text \(title ?? "-") \(text)"
            default: "other"
            }
        }
        #expect(explanation.parts.map(kind) == ["mock A", "mock B", "text C fc", "text D fd", "text E fe", "text F ff"], "two pages at most: the third is a fallback, the empty and the long ones too")
    }

    @Test("a page of 60,000 characters is drawn, one of 60,001 and an empty one are their fallbacks, each alone")
    func pageLimit() throws {
        func first(_ html: String) throws -> Explanation.Part { try mocks([("T", html, "F")]).parts[0] }
        if case .mock = try first(String(repeating: "x", count: 60_000)) {} else { Issue.record("a page of 60,000 characters is a mock") }
        guard case .text(_, let over, _) = try first(String(repeating: "x", count: 60_001)) else { Issue.record("a page of 60,001 is a text"); return }
        #expect(over == "F")
        guard case .text = try first("") else { Issue.record("an empty page is a text"); return }
        guard case .text = try first("\n\t ") else { Issue.record("a page of white space is a text"); return }
    }

    @Test("a mock that lacks a member, or a page that is not a string, makes the explanation not read: the request stays")
    func notRead() throws {
        var json = try mockSample()
        var explanation = json["explanation"] as! [String: Any]
        explanation["parts"] = [["type": "mock", "title": "T", "fallback": "F"]]
        json["explanation"] = explanation
        let read = try request(json)
        #expect(read.explanation == nil && !read.context.isEmpty)
        explanation["parts"] = [["type": "mock", "title": "T", "html": 3, "fallback": "F"]]
        json["explanation"] = explanation
        #expect(try request(json).explanation == nil)
    }

    @Test("the title is one line and the fallback may have lines: a hidden character is shown as a question mark")
    func shownText() throws {
        let explanation = try mocks([("one\nline", "<p>x</p>", "two\nlines")])
        guard case .mock(let title, _, let fallback) = explanation.parts[0] else { Issue.record("a mock"); return }
        #expect(title == "one?line" && fallback == "two\nlines")
    }

    private func parts(_ json: String) throws -> [Explanation.Part] {
        let text = #"{"summary":"s","background":{"about":"a","whyNow":"w","ifNobodyDecides":"i","terms":[]},"parts":\#(json)}"#
        return try JSONDecoder().decode(Explanation.self, from: Data(text.utf8)).parts
    }

    @Test("a text part's tone and a table's tones are read as the node's words; any other word, or one that is not a word, is no tone")
    func tones() throws {
        let read = try parts(#"""
        [{"type":"text","text":"a","tone":"warn"},{"type":"text","text":"b","tone":"good"},{"type":"text","text":"c","tone":"loud"},{"type":"text","text":"d","tone":7},{"type":"text","text":"e"},
         {"type":"table","columns":["n","v"],"rows":[["a","1"],["b","2"]],"tones":[{"row":0,"column":1,"tone":"warn"},{"row":1,"column":0,"tone":"good"},{"row":0,"column":1,"tone":"good"},{"row":1,"column":1,"tone":"loud"},{"row":"x","column":1,"tone":"warn"},{"column":1,"tone":"warn"},7]}]
        """#)
        let tones = read.compactMap { part -> Explanation.Tone?? in if case .text(_, _, let tone) = part { tone } else { nil } }
        #expect(tones == [.warn, .good, nil, nil, nil])
        guard case .table(_, _, _, _, let cells) = read[5] else { Issue.record("not a table"); return }
        #expect(cells == [Explanation.CellTone(row: 0, column: 1, tone: .warn), Explanation.CellTone(row: 1, column: 0, tone: .good)], "a cell once (the first says it), and an entry that does not read is left out")
    }

    @Test("a table whose tones are not a list is drawn untoned, and the table is read")
    func tonesNotAList() throws {
        guard case .table(_, _, let rows, _, let cells) = try parts(#"[{"type":"table","columns":["n"],"rows":[["a"]],"tones":"warn"}]"#)[0] else { Issue.record("not a table"); return }
        #expect(rows == [["a"]] && cells.isEmpty)
    }
}
