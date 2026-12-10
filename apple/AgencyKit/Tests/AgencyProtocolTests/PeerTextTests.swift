@testable import AgencyProtocol
import Testing

@Suite("A sentence another node wrote is drawn on one line, cut short")
struct PeerTextTests {
    @Test("a sentence of 200 characters is whole, one of 201 is cut at 200 with an ellipsis")
    func bound() {
        let edge = String(repeating: "a", count: 200)
        #expect(PeerText.most == 200)
        #expect(PeerText.shown(edge) == edge)
        #expect(PeerText.shown(edge + "b") == edge + "…")
    }

    @Test("characters are counted as a person counts them: a flag or an emoji of several code points is not cut in the middle")
    func graphemes() {
        let family = "👨‍👩‍👧"
        let text = String(repeating: family, count: 201)
        #expect(PeerText.shown(text) == String(repeating: family, count: 200) + "…")
    }

    @Test("a space at the cut does not stand before the ellipsis")
    func trailingSpace() {
        #expect(PeerText.shown(String(repeating: "a", count: 199) + " bcd") == String(repeating: "a", count: 199) + "…")
    }

    @Test("a character that hides or reorders text, and a line break, is a ? as in every label")
    func hidden() {
        #expect(PeerText.shown("no\nroute\u{202E}") == "no?route?")
    }
}
