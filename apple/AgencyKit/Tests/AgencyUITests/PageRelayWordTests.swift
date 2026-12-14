import Foundation
import Testing
@testable import AgencyUI

/// The app takes four bare words from the page relay and refuses every other message (agency#4111): the words that carry a place, a pick or a recommended option as text are the places' and the proposal's.
@Suite("The app takes exactly four words from the page relay")
struct PageRelayWordTests {
    static let four = ["agency-page-ready", "agency-page-drawn", "agency-page-beat", "agency-page-moved"]

    /// What the relay can say, or a page can make look like it, and is not one of the four.
    static var refused: [Any] { [
        "agency-page-probe-done", "agency-page-pick-ended", "agency-page-pong", "agency-page-ping", "agency-page-places []", "agency-page-places ", "agency-page-picked p1",
        "agency-page-recommends x", "agency-page-recommends ", "agency-page-pick ", "agency-page-pick-end", "agency-page-show p1",
        "agency-page-ready ", " agency-page-ready", "agency-page-ready\n", "agency-page-ready x", "agency-page-readyx", "AGENCY-PAGE-READY", "agency-page-Ready", "agency-page-drawn,agency-page-beat",
        "ready", "drawn", "", " ", String(repeating: "x", count: 10_000), String(repeating: "agency-page-ready", count: 2),
        5, 0.5, true, NSNull(), ["agency-page-ready"], ["kind": "agency-page-ready"], Data("agency-page-ready".utf8),
    ] }

    @Test("each of the four is a word, and is the word of its own text")
    func fourWords() {
        for text in Self.four { #expect(PageRelayWord(from: text)?.rawValue == text, "\(text)") }
        #expect(PageRelayWord.allCases.map(\.rawValue) == Self.four)
    }

    @Test("every other message is no word")
    func everythingElseRefused() {
        for message in Self.refused { #expect(PageRelayWord(from: message) == nil, "\(message)") }
    }

    @Test("the script that forwards the words is given the same four")
    func scriptJSON() throws {
        let data = try #require(PageRelayWord.json.data(using: .utf8))
        #expect(try JSONSerialization.jsonObject(with: data) as? [String] == Self.four)
    }
}
