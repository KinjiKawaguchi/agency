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
        guard case .text(nil, let text) = explanation.parts[0] else { Issue.record("part 0 is not a text"); return }
        #expect(text.hasPrefix("One more agent costs usage"))
        guard case .delta(let deltaTitle, let rows) = explanation.parts[1] else { Issue.record("part 1 is not a delta"); return }
        #expect(deltaTitle == "If a second agent is added" && rows.map(\.effect) == [.better, .worse, nil])
        #expect(rows.map(\.label) == ["Epic done", "Weekly usage", "Open pull requests"] && rows[0].from == "Dec 1" && rows[0].to == "Nov 27")
        guard case .table(_, let columns, let tableRows, let recommended) = explanation.parts[2] else { Issue.record("part 2 is not a table"); return }
        #expect(columns == ["", "Approve", "Reject"] && tableRows.count == 2 && tableRows[0] == ["Epic done", "Nov 27", "Dec 1"] && recommended == 1)
        guard case .bars(_, let items, let decimals, let max, let unit) = explanation.parts[3] else { Issue.record("part 3 is not bars"); return }
        #expect(items.map(\.value) == [612, 655, 701, 698] && decimals == 1 && max == 1000 && unit == "%")
        guard case .checklist(_, let checks) = explanation.parts[4] else { Issue.record("part 4 is not a checklist"); return }
        #expect(checks.map(\.done) == [true, false])
        guard case .caution(let caution) = explanation.parts[5], case .source(let source) = explanation.parts[6] else { Issue.record("parts 5 and 6 are a caution and a source"); return }
        #expect(caution.hasPrefix("The usage limit") && source.hasPrefix("The board's forecast"))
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
        guard case .text(_, let text) = explanation.parts[0], case .caution(let caution) = explanation.parts[1], case .source(let source) = explanation.parts[2] else { Issue.record("shape"); return }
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
}
