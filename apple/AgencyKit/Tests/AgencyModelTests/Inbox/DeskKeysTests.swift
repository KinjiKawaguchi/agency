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
}
