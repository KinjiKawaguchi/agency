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
        #expect(gate.taking("agency-page-places []") == .places("[]"))
    }

    @Test("each of the two counts once, and nothing else counts")
    func once() {
        var gate = PageNewsGate()
        gate.hear(.drawn)
        #expect(gate.taking("agency-page-recommends ship") == .recommends("ship"))
        #expect(gate.taking("agency-page-recommends other") == nil)
        #expect(gate.taking("agency-page-places []") == .places("[]"))
        #expect(gate.taking("agency-page-places [{}]") == nil)
        for message in ["agency-page-picked costs", "agency-page-pick-ended", "agency-page-ready", "", "agency-page-places"] { #expect(gate.taking(message) == nil, "\(message)") }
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
