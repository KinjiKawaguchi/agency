import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A comment's place line as docs/protocol.md ("Comments") writes and reads it, and the relay's places and recommendation as the app takes them ("Places and the page's recommendation").
@Suite("The places of a request's page")
struct PagePlacesTests {
    private let costs = PagePlace(id: "costs", heading: "What it costs")

    @Test("a comment about a place carries its line first in the signed text, and a place without words says nothing")
    func sent() {
        #expect(PagePlaces.sentText("  Too high?\n", place: costs) == "[place #costs: What it costs]\nToo high?")
        #expect(PagePlaces.sentText(" Too high? ", place: nil) == "Too high?")
        #expect(PagePlaces.sentText("  \n ", place: costs) == "")
        #expect(PagePlaces.sentText("Why?", place: PagePlace(id: "plan", heading: " Two\nlines\u{202E} here ")) == "[place #plan: Two lines? here]\nWhy?")
    }

    @Test("a message with the line is about that place, and the rest is its words")
    func placed() {
        let placed = PagePlaces.placed("[place #costs: What it costs]\nToo high?\nAnd more.")
        #expect(placed.place == costs && placed.body == "Too high?\nAnd more.")
        let crlf = PagePlaces.placed("[place #costs: What it costs]\r\nwords")
        #expect(crlf.place == nil && crlf.body == "[place #costs: What it costs]\r\nwords")
    }

    @Test("texts that only look like a line are words as they are")
    func lookAlikes() {
        let texts = [
            "[place #costs: What it costs]", "[place #costs: What it costs] \nwords", " [place #costs: What it costs]\nwords", "[place #-costs: What it costs]\nwords",
            "[place #costs:  ]\nwords", "[place #costs:What it costs]\nwords", "[place costs: What it costs]\nwords", "[Place #costs: What it costs]\nwords",
            "[place #co\u{e9}sts: What it costs]\nwords", "[place #\(String(repeating: "a", count: 101)): What]\nwords", "words\n[place #costs: What it costs]\nmore", "[place #: x]\nwords",
        ]
        for text in texts {
            let placed = PagePlaces.placed(text)
            #expect(placed.place == nil && placed.body == text, "\(text)")
        }
    }

    @Test("any place and any words read back exactly as sent")
    func roundTrip() {
        var random = SystemRandomNumberGenerator()
        let first = Array("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789")
        let rest = first + ["_", "-"]
        let alphabet: [Character] = ["a", "]", "[", ":", "#", "\u{e9}", "日", "😀", " "]
        for _ in 0..<300 {
            let id = String(first.randomElement(using: &random)!) + String((0..<Int.random(in: 0..<99, using: &random)).map { _ in rest.randomElement(using: &random)! })
            let heading = String((0..<Int.random(in: 1..<60, using: &random)).map { _ in alphabet.randomElement(using: &random)! }) + "h"
            let words = String((0..<Int.random(in: 1..<200, using: &random)).map { _ in (alphabet + ["\n"]).randomElement(using: &random)! }) + "w"
            let sent = PagePlaces.sentText(words, place: PagePlace(id: id, heading: heading))
            let placed = PagePlaces.placed(sent)
            #expect(placed.place?.id == id)
            #expect(sent == "[place #\(placed.place?.id ?? ""): \(placed.place?.heading ?? "")]\n\(placed.body)")
        }
    }

    @Test("the relay's list is taken whole, and a list that is wrong in part is not trusted in part")
    func list() {
        #expect(PagePlaces.places(from: #"[{"id":"costs","heading":"What it costs"},{"id":"plan","heading":"The plan"}]"#) == [costs, PagePlace(id: "plan", heading: "The plan")])
        #expect(PagePlaces.places(from: "[]") == [])
        #expect(PagePlaces.places(from: #"[{"id":"a","heading":" A‮B "}]"#) == [PagePlace(id: "a", heading: "A?B")])
        let tooMany = "[" + (0...PagePlaces.mostPlaces).map { #"{"id":"p\#($0)","heading":"P"}"# }.joined(separator: ",") + "]"
        let wrong = [
            "", "{}", "null", "not json", #"[{"id":"a","heading":"A"}"#, #"[{"id":"a","heading":"A"},{"id":"a","heading":"B"}]"#, #"[{"id":"a","heading":"A","more":1}]"#,
            #"[{"id":"a"}]"#, #"[{"id":"-a","heading":"A"}]"#, #"[{"id":1,"heading":"A"}]"#, #"[{"id":"a","heading":null}]"#, #"[{"id":"a","heading":"   "}]"#,
            #"[{"id":"a","heading":"\#(String(repeating: "h", count: PagePlaces.mostHeading + 1))"}]"#, #"[{"id":"a","heading":"A"},"b"]"#, tooMany,
        ]
        for text in wrong { #expect(PagePlaces.places(from: text) == nil, "\(text)") }
        let most = "[" + (1...PagePlaces.mostPlaces).map { #"{"id":"p\#($0)","heading":"P"}"# }.joined(separator: ",") + "]"
        #expect(PagePlaces.places(from: most)?.count == PagePlaces.mostPlaces)
    }

    @Test("a recommendation is only a key of the relay's shape")
    func recommendation() {
        #expect(PagePlaces.recommendedOption("ship") == "ship")
        #expect(PagePlaces.recommendedOption(String(repeating: "o", count: PagePlaces.mostOption)) != nil)
        for text in ["", String(repeating: "o", count: PagePlaces.mostOption + 1), "ship\n", "sh\u{202E}ip", "a\u{0}"] { #expect(PagePlaces.recommendedOption(text) == nil, "\(text)") }
    }

    @Test("the relay's words about the page are read whole, and nothing else is one")
    func news() {
        #expect(PageNews(message: "agency-page-places []") == .places("[]"))
        #expect(PageNews(message: "agency-page-recommends ship") == .recommends("ship"))
        #expect(PageNews(message: "agency-page-recommends \u{301}x") == .recommends("\u{301}x"))
        for text in ["agency-page-places", "agency-page-picked a", " agency-page-places []", "agency-page-ready", "agency-page-places " + String(repeating: "x", count: PageNews.mostCharacters)] {
            #expect(PageNews(message: text) == nil, "\(text.prefix(40))")
        }
    }

    @Test("the first list and the first recommendation are kept, and one not of the relay's shape is not taken")
    func report() {
        let report = PageReport()
            .after(.places(#"[{"id":"costs","heading":"What it costs"}]"#)).after(.places(#"[{"id":"other","heading":"Other"}]"#))
            .after(.recommends("wait")).after(.recommends("go"))
        #expect(report.places == [costs] && report.recommends == "wait")
        let wrong = PageReport().after(.places("[{}]")).after(.recommends("w\u{202E}ait"))
        #expect(wrong.places == nil && wrong.recommends == nil)
    }

    @Test("the page's recommendation is shown only for a key of the options")
    func recommendedAmong() throws {
        let options = try JSONDecoder().decode([RequestOption].self, from: Data(#"[{"key":"go","text":"Release","isRecommended":true},{"key":"wait","text":"Wait","isRecommended":false}]"#.utf8))
        #expect(PageReport(recommends: "wait").recommended(among: options)?.key == "wait")
        #expect(PageReport(recommends: "Wait").recommended(among: options) == nil)
        #expect(PageReport().recommended(among: options) == nil)
    }

    @Test("comments are listed by place: the page's places in its order with its headings, then the places it does not have")
    func byPlace() throws {
        let report = PageReport(places: [costs, PagePlace(id: "plan", heading: "The plan"), PagePlace(id: "risk", heading: "Risks")])
        let at = try JSONDecoder().decode(Instant.self, from: Data(#""2026-12-01T00:00:00Z""#.utf8))
        func post(_ id: Int, _ place: PagePlace?) -> Post { Post(id: id, who: "Lead", isFromViewer: false, at: at, text: "w\(id)", choice: nil, place: place) }
        let posts = [post(1, PagePlace(id: "gone", heading: "Old")), post(2, PagePlace(id: "plan", heading: "As it was")), post(3, nil), post(4, PagePlace(id: "costs", heading: "C")), post(5, PagePlace(id: "plan", heading: "P"))]
        let groups = report.commentsByPlace(posts)
        #expect(groups.map(\.place.id) == ["costs", "plan", "gone"])
        #expect(groups.map(\.place.heading) == ["What it costs", "The plan", "Old"])
        #expect(groups.map(\.isInPage) == [true, true, false])
        #expect(groups.map { $0.comments.map(\.id) } == [[4], [2, 5], [1]])
        #expect(report.shown(PagePlace(id: "costs", heading: "C")).heading == "What it costs")
    }

    @Test("a draft about a place sends, counts and is held by the text with the line first")
    func draft() {
        let draft = DeskDraft(text: " Too high? ", optionKey: nil, place: costs)
        #expect(draft.sentText == "[place #costs: What it costs]\nToo high?")
        let words = String(repeating: "a", count: CommentLimit.characters)
        #expect(CommentLimit.over(DeskDraft(text: words).sentText) == 0)
        #expect(CommentLimit.over(DeskDraft(text: words, place: costs).sentText) == "[place #costs: What it costs]\n".unicodeScalars.count)
        #expect(!DeskDraft(place: costs).isEmpty)
    }
}
