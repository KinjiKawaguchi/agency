import Testing

@testable import AgencyModel

@Suite("The inbox's keys for a hardware keyboard")
struct DeskKeysTests {
    @Test("1 to 9 pick the first nine options, and the tenth has no key")
    func pickKeys() {
        #expect((0..<9).map { DeskKeys.pickKey(at: $0) } == "123456789".map { Optional($0) })
        #expect(DeskKeys.pickKey(at: 9) == nil)
        #expect(DeskKeys.pickKey(at: -1) == nil)
    }

    @Test("j and k move one request along the list, and stay at either end")
    func neighbours() {
        let ids = ["a", "b", "c"]
        #expect(DeskKeys.neighbour(of: "b", step: 1, in: ids) == "c")
        #expect(DeskKeys.neighbour(of: "b", step: -1, in: ids) == "a")
        #expect(DeskKeys.neighbour(of: "c", step: 1, in: ids) == nil, "the last has no next, and it does not wrap to the first")
        #expect(DeskKeys.neighbour(of: "a", step: -1, in: ids) == nil)
    }

    @Test("with nothing open, forward opens the first and back the last; a request that left the list does the same")
    func nothingOpen() {
        let ids = ["a", "b", "c"]
        #expect(DeskKeys.neighbour(of: nil, step: 1, in: ids) == "a")
        #expect(DeskKeys.neighbour(of: nil, step: -1, in: ids) == "c")
        #expect(DeskKeys.neighbour(of: "gone", step: 1, in: ids) == "a")
        #expect(DeskKeys.neighbour(of: nil, step: 1, in: []) == nil)
        #expect(DeskKeys.neighbour(of: "a", step: 0, in: ids) == nil)
    }

    @Test("the box is drawn on the page and again in the sheet: with both drawn, one press picks in exactly one box, the one in front")
    func oneBoxBindsTheKeys() {
        let pageOnly = [DeskKeys.bindsOptionKeys(isTyping: false, isBehindSheet: false)]
        #expect(pageOnly.filter { $0 }.count == 1, "the page's box binds them while no sheet is up")
        let withSheet = [
            DeskKeys.bindsOptionKeys(isTyping: false, isBehindSheet: true),
            DeskKeys.bindsOptionKeys(isTyping: false, isBehindSheet: false),
        ]
        #expect(withSheet == [false, true], "the page's box under the sheet binds none, the sheet's binds them")
    }

    @Test("a text field with the focus takes the keys from every box")
    func typingBindsNone() {
        #expect(!DeskKeys.bindsOptionKeys(isTyping: true, isBehindSheet: false))
        #expect(!DeskKeys.bindsOptionKeys(isTyping: true, isBehindSheet: true))
    }

    @Test("⌘ Return is bound by the box in front only: with the page's box and the sheet's both drawn, one press sends from exactly one")
    func oneBoxBindsTheSendKey() {
        #expect([DeskKeys.bindsSendKey(isBehindSheet: false)].filter { $0 }.count == 1, "no sheet: the page's box")
        #expect([DeskKeys.bindsSendKey(isBehindSheet: true), DeskKeys.bindsSendKey(isBehindSheet: false)] == [false, true], "a sheet is up: the sheet's box only")
    }
}
