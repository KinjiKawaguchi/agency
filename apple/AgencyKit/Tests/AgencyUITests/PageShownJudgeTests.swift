#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Testing

@Suite("A real-WebKit row of the hang watch fails if its view was reported hidden")
struct PageShownJudgeTests {
    private let shown: PageShownJudge.Visibility = [(0, true)]
    private let steady: [Double] = [1, 2.1, 3.2, 4.3, 5.4, 6.5, 7.6, 8.7]

    @Test("a healthy page that was shown, beat eight times and never went quiet for longer than the gap has nothing wrong")
    func healthyIsClean() {
        #expect(PageShownJudge.healthyProblems(beats: steady, visibility: shown, beatGap: 3, atLeast: 8).isEmpty)
    }

    @Test("a healthy page's row is wrong when the view was reported hidden once, however well the beats went")
    func healthyHidden() {
        #expect(!PageShownJudge.healthyProblems(beats: steady, visibility: [(0, true), (4, false), (5, true)], beatGap: 3, atLeast: 8).isEmpty)
        #expect(!PageShownJudge.healthyProblems(beats: steady, visibility: [(0, false)], beatGap: 3, atLeast: 8).isEmpty)
    }

    @Test("a healthy page's row is wrong when the window never said, when too few beats came, and when two were apart by more than the gap")
    func healthyBeats() {
        #expect(!PageShownJudge.healthyProblems(beats: steady, visibility: [], beatGap: 3, atLeast: 8).isEmpty)
        #expect(!PageShownJudge.healthyProblems(beats: Array(steady.dropLast()), visibility: shown, beatGap: 3, atLeast: 8).isEmpty)
        #expect(!PageShownJudge.healthyProblems(beats: [1, 2, 3, 6.5, 7, 8, 9, 10], visibility: shown, beatGap: 3, atLeast: 8).isEmpty)
        #expect(PageShownJudge.healthyProblems(beats: [1, 2, 3, 6, 7, 8, 9, 10], visibility: shown, beatGap: 3, atLeast: 8).isEmpty, "a gap of exactly the beat gap is allowed")
    }

    @Test("a hung page's row has nothing wrong when it was shown and told within the time, and is wrong when it was hidden, told late or never told")
    func hang() {
        #expect(PageShownJudge.hangProblems(deliveredAt: 10, toldAt: 16, visibility: shown, within: 20).isEmpty)
        #expect(PageShownJudge.hangProblems(deliveredAt: 10, toldAt: 30, visibility: shown, within: 20).isEmpty, "exactly the time is allowed")
        #expect(!PageShownJudge.hangProblems(deliveredAt: 10, toldAt: 31, visibility: shown, within: 20).isEmpty)
        #expect(!PageShownJudge.hangProblems(deliveredAt: 10, toldAt: nil, visibility: shown, within: 20).isEmpty)
        #expect(!PageShownJudge.hangProblems(deliveredAt: 10, toldAt: 16, visibility: [(0, true), (3, false)], within: 20).isEmpty)
        #expect(!PageShownJudge.hangProblems(deliveredAt: 10, toldAt: 16, visibility: [], within: 20).isEmpty)
    }
}
#endif
