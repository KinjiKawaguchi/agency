@testable import AgencyModel
import Testing

@Suite("Which entries of a conversation have just come")
struct ThreadArrivalTests {
    @Test("entries after the old last one are the arrivals")
    func newAtTheEnd() {
        #expect(ThreadArrival.ids(from: ["a", "b"], to: ["a", "b", "c", "d"]) == ["c", "d"])
    }

    @Test("the first fill of a thread arrives as nothing")
    func firstFill() {
        #expect(ThreadArrival.ids(from: [], to: ["a", "b"]).isEmpty)
    }

    @Test("earlier entries unfolded above the shown ones are not arrivals")
    func unfolded() {
        #expect(ThreadArrival.ids(from: ["c", "d"], to: ["a", "b", "c", "d"]).isEmpty)
    }

    @Test("an unchanged thread has no arrivals")
    func unchanged() {
        #expect(ThreadArrival.ids(from: ["a", "b"], to: ["a", "b"]).isEmpty)
    }

    @Test("a thread that lost its last entry has no arrivals to name")
    func lostTheLast() {
        #expect(ThreadArrival.ids(from: ["a", "b"], to: ["a", "x"]).isEmpty)
    }
}
