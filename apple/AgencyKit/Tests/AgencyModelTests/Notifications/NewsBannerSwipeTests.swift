import Testing

@testable import AgencyModel

@Suite("A banner follows the finger that drags it")
struct NewsBannerSwipeTests {
    @Test("an upward drag moves the banner as far as the finger")
    func followsUp() {
        #expect(NewsBannerSwipe.offset(for: 0) == 0)
        #expect(NewsBannerSwipe.offset(for: -1) == -1)
        #expect(NewsBannerSwipe.offset(for: -137.5) == -137.5)
    }

    @Test("a downward drag is held back: it moves less than the finger, grows with it, and never reaches the limit")
    func heldBackDown() {
        var last = 0.0
        for translation in stride(from: 1.0, through: 2000.0, by: 37.0) {
            let offset = NewsBannerSwipe.offset(for: translation)
            #expect(offset > last, "it still follows the finger a little at \(translation)")
            #expect(offset < translation, "and less than the finger at \(translation)")
            #expect(offset < NewsBannerSwipe.resistance, "and never as far as the limit at \(translation)")
            last = offset
        }
    }

    @Test("the banners close when the drag is projected to end 60 points up or more, and not before, and not by a drag down")
    func dismissal() {
        #expect(NewsBannerSwipe.dismisses(projectedEnd: -60))
        #expect(NewsBannerSwipe.dismisses(projectedEnd: -400))
        #expect(!NewsBannerSwipe.dismisses(projectedEnd: -59.9))
        #expect(!NewsBannerSwipe.dismisses(projectedEnd: 0))
        #expect(!NewsBannerSwipe.dismisses(projectedEnd: 300))
    }
}
