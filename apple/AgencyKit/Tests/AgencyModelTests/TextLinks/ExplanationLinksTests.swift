import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The links in an explanation's free texts (`docs/protocol.md`, "Rich requests", "Links"; `docs/apple.md`, "Links and selection"). Which words are links is decided by
/// `LinkedText`, and `AuthoredTextGuardTests` holds that every free text below is drawn through it; this suite holds what each of them comes to for the four kinds of address an
/// author may write.
@Suite("Links in an explanation's free texts")
struct ExplanationLinksTests {
    /// An https address, a `javascript:` and a `file:` one, and a Markdown link whose words are not its target: in one line, so that it is a valid summary and term too.
    private static let words = "Open https://example.com/pull/12 now, not javascript:alert(1) or file:///etc/passwd, see [the report](https://evil.example/x) first."

    private static var json: String {
        let w = words
        return """
        {"summary":"\(w)","background":{"about":"\(w)","whyNow":"\(w)","ifNobodyDecides":"\(w)","terms":[{"term":"\(w)","meaning":"\(w)"}]},
         "parts":[
          {"type":"text","title":"\(w)","text":"\(w)"},
          {"type":"table","title":"\(w)","columns":["\(w)","b"],"rows":[["\(w)","\(w)"]]},
          {"type":"checklist","title":"\(w)","items":[{"text":"\(w)","done":true}]},
          {"type":"caution","text":"\(w)"},
          {"type":"source","text":"\(w)"}
         ]}
        """
    }

    /// Every free text of an explanation, as the view draws it through `AuthoredText`: the labels of a change and of bars, and a mock's page, are not among them.
    private static func freeTexts(of explanation: Explanation) -> [String] {
        var texts = [explanation.summary, explanation.background.about, explanation.background.whyNow, explanation.background.ifNobodyDecides]
        texts += explanation.background.terms.map { "\($0.term): \($0.meaning)" }
        for part in explanation.parts {
            switch part {
            case .text(let title, let text, _): texts += [title, text].compactMap { $0 }
            case .table(let title, let columns, let rows, _, _): texts += [title].compactMap { $0 } + columns + rows.flatMap { $0 }
            case .checklist(let title, let items): texts += [title].compactMap { $0 } + items.map(\.text)
            case .caution(let text), .source(let text): texts.append(text)
            case .delta, .bars, .mock: break
            }
        }
        return texts
    }

    private static func explanation() throws -> Explanation {
        try JSONDecoder().decode(Explanation.self, from: Data(json.utf8))
    }

    @Test("every free text of an explanation has the fixture, so that none is left unchecked")
    func fixtureReachesEveryField() throws {
        let texts = Self.freeTexts(of: try Self.explanation())
        #expect(texts.count == 16, "summary, three of the background, one term, a text and its title, a table with its title, two headings and two cells, a checklist with its title and item, a caution, a source")
        #expect(texts.allSatisfy { $0.contains("https://example.com/pull/12") || $0 == "b" })
    }

    @Test("in each free text the https address is a link, the javascript: and file: ones are not, and the Markdown link keeps its target in view")
    func linksOfEachFreeText() throws {
        for text in Self.freeTexts(of: try Self.explanation()) where text != "b" {
            let attributed = LinkedText.attributed(text, repository: nil)
            let targets = attributed.runs.compactMap { $0.link?.absoluteString }
            // A term is its name and its meaning, each the fixture, so its two addresses come twice.
            let copies = text.components(separatedBy: Self.words).count - 1
            #expect(targets == Array(repeating: ["https://example.com/pull/12", "https://evil.example/x"], count: copies).flatMap { $0 }, Comment(rawValue: text))
            #expect(String(attributed.characters) == text, "the words are as the author wrote them")
            #expect(String(attributed.characters).contains("[the report](https://evil.example/x)"), "a link cannot pass for another: its target is written next to its words")
            for plain in ["javascript:alert(1)", "file:///etc/passwd"] {
                let run = attributed.runs.first { String(attributed[$0.range].characters).contains(plain) }
                #expect(run?.link == nil, Comment(rawValue: plain))
            }
        }
    }

    @Test("an address in a label of a change or of bars, and in a mock, is not drawn as a link: they are not among the free texts")
    func labelsAndMocksAreNotFreeTexts() throws {
        let json = #"{"summary":"s","background":{"about":"","whyNow":"","ifNobodyDecides":""},"parts":[{"type":"delta","rows":[{"label":"https://example.com/a","from":"1","to":"2"}]},{"type":"bars","items":[{"label":"https://example.com/b","value":3}],"decimals":0},{"type":"mock","title":"https://example.com/c","html":"<p>x</p>","fallback":"https://example.com/d"}]}"#
        let explanation = try JSONDecoder().decode(Explanation.self, from: Data(json.utf8))
        #expect(Self.freeTexts(of: explanation) == ["s", "", "", ""], "only the summary and the three empty background texts: no label and no mock text")
    }
}
