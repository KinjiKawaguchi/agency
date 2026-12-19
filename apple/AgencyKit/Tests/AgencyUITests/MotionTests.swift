#if canImport(SwiftUI) && os(macOS)
import SwiftUI
import Testing
@testable import AgencyUI

@Suite("How things move")
struct MotionTests {
    @Test("a change moves with the spring, and only fades under Reduce Motion")
    func change() {
        #expect(Motion.animation(reducesMotion: false) == Motion.spring)
        #expect(Motion.animation(reducesMotion: true) == Motion.fade)
        #expect(Motion.spring != Motion.fade)
    }

    @Test("a scroll the app makes moves with the spring, and is not animated under Reduce Motion")
    func scroll() {
        #expect(Motion.scroll(reducesMotion: false) == Motion.spring)
        #expect(Motion.scroll(reducesMotion: true) == nil)
    }
}
#endif
