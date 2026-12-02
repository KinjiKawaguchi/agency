@testable import AgencyModel
import Foundation
import Testing

@Suite("What a mock's frame shows")
struct MockFrameStateTests {
    @Test("the page is drawn from what the take-out gave, and the words stand in the frame until it has")
    func pageFromTheTakeOut() {
        #expect(MockFrameState.preparing.after(.takenOut("<p>clean</p>")) == .page("<p>clean</p>"))
        #expect(!MockFrameState.preparing.isPage && MockFrameState.page("x").isPage)
    }

    @Test("a take-out that gave nothing, a page that could not load and a navigation after the first are the fallback")
    func fallbacks() {
        #expect(MockFrameState.preparing.after(.takenOut(nil)) == .fallback(.takeOutFailed))
        #expect(MockFrameState.preparing.after(.loadFailed) == .fallback(.couldNotLoad))
        #expect(MockFrameState.page("x").after(.loadFailed) == .fallback(.couldNotLoad))
        #expect(MockFrameState.page("x").after(.navigationAttempt) == .fallback(.navigated))
        #expect(MockFrameState.preparing.after(.navigationAttempt) == .fallback(.navigated))
    }

    @Test("once the words stand in place of the page nothing brings the page back, and a later take-out changes nothing")
    func fallbackStays() {
        for reason in [MockFrameState.Reason.takeOutFailed, .couldNotLoad, .navigated] {
            let state = MockFrameState.fallback(reason)
            #expect(state.after(.takenOut("<p>late</p>")) == state && state.after(.loadFailed) == state && state.after(.navigationAttempt) == state)
        }
        #expect(MockFrameState.page("a").after(.takenOut("b")) == .page("a"), "a second answer does not replace the page")
    }
}
