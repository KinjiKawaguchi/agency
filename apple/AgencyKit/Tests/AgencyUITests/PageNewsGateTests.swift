import AgencyModel
import Foundation
import Testing
@testable import AgencyUI

/// The relay's words about the drawn page reach the app only once the page is drawn, each once, and only of their two words (docs/protocol.md, "Places and the page's recommendation").
@Suite("The words about the page pass the gate only after the page is drawn, each once")
struct PageNewsGateTests {
    @Test("before the page is drawn no word about it counts")
    func beforeDrawn() {
        var gate = PageNewsGate()
        gate.hear(.ready)
        #expect(gate.taking("agency-page-places []") == nil)
        #expect(gate.taking("agency-page-recommends ship") == nil)
        gate.hear(.drawn)
        #expect(gate.taking("agency-page-places []") == "agency-page-places []")
    }

    @Test("each of the two counts once, and nothing else counts")
    func once() {
        var gate = PageNewsGate()
        gate.hear(.drawn)
        #expect(gate.taking("agency-page-recommends ship") == "agency-page-recommends ship")
        #expect(gate.taking("agency-page-recommends other") == nil)
        #expect(gate.taking("agency-page-places []") == "agency-page-places []")
        #expect(gate.taking("agency-page-places [{}]") == nil)
        for message in ["agency-page-picked costs", "agency-page-pick-ended", "agency-page-ready", "", "agency-page-places"] { #expect(gate.taking(message) == nil, "\(message)") }
    }

    @Test("a message over the longest is not passed on, and does not use up its word")
    func longest() {
        var gate = PageNewsGate()
        gate.hear(.drawn)
        let word = "agency-page-recommends "
        let over = word + String(repeating: "a", count: PageNewsGate.mostCharacters - word.utf16.count + 1)
        #expect(gate.taking(over) == nil)
        let most = String(over.dropLast())
        #expect(gate.taking(most) == most)
    }

    @Test("the gate spells the words and the longest message as the app reads them, and each message it passes on is read")
    func sameAsTheModel() {
        #expect(PageNewsGate.words == [PageNews.placesWord, PageNews.recommendsWord])
        #expect(PageNewsGate.mostCharacters == PageNews.mostCharacters)
        var gate = PageNewsGate()
        gate.hear(.drawn)
        #expect(gate.taking("agency-page-places []").flatMap(PageNews.init(message:)) == .places("[]"))
        #expect(gate.taking("agency-page-recommends ship").flatMap(PageNews.init(message:)) == .recommends("ship"))
    }

    @Test("an unsupported selection from a drawn relay is dropped")
    func selectionIsDropped() {
        var gate = PageNewsGate()
        gate.hear(.drawn)
        let selected = #"agency-page-selection {"placeId":"cost","text":"Cost per month","left":20,"bottom":60}"#
        #expect(gate.taking(selected) == nil)
        #expect(PageNews(message: selected) == nil)
        #expect(gate.taking("agency-page-places []") == "agency-page-places []")
    }

    @Test("the script that forwards them is given the same two words")
    func scriptJSON() throws {
        let data = try #require(PageNewsGate.json.data(using: .utf8))
        #expect(try JSONSerialization.jsonObject(with: data) as? [String] == ["agency-page-places ", "agency-page-recommends "])
        let files = try #require(PageRelayFiles.bundled())
        let relay = String(decoding: files.answer(for: URL(string: "agency-page://relay/frame/page.js")).body, as: UTF8.self)
        #expect(relay.contains("'agency-page-places '") && relay.contains("'agency-page-recommends '"))
    }
}
