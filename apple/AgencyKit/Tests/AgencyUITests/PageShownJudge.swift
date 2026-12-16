#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation

/// What a real-WebKit row of the hang watch must show beside its own result, so that it cannot pass for the wrong reason: the watch does not tell a page whose view is hidden (beats stop without a hang),
/// so a row that ran with the view reported hidden would pass under the hidden rule and show nothing of the shown rule. Each function returns what is wrong, and nothing when the row proves what it says
/// (agency#4572).
enum PageShownJudge {
    typealias Visibility = [(at: TimeInterval, isShown: Bool)]

    /// A healthy page's row: the view was reported shown, and only shown, throughout; at least `atLeast` beats were heard, and no gap between two of them is longer than `beatGap`.
    static func healthyProblems(beats: [TimeInterval], visibility: Visibility, beatGap: TimeInterval, atLeast: Int) -> [String] {
        var problems = hiddenProblems(visibility)
        if beats.count < atLeast { problems.append("\(beats.count) beats were heard, fewer than \(atLeast)") }
        let widest = zip(beats, beats.dropFirst()).map { $1 - $0 }.max() ?? 0
        if widest > beatGap { problems.append(String(format: "two beats were %.2f seconds apart, more than the %.2f of the beat gap", widest, beatGap)) }
        return problems
    }

    /// A hung page's row: the view was reported shown, and only shown, until the page was told, and it was told within `within` seconds of its delivery, which is well before the limit the hidden rule gives.
    static func hangProblems(deliveredAt: TimeInterval, toldAt: TimeInterval?, visibility: Visibility, within: TimeInterval) -> [String] {
        var problems = hiddenProblems(visibility)
        guard let toldAt else { return problems + ["the page was never told"] }
        if toldAt - deliveredAt > within { problems.append(String(format: "the page was told %.1f seconds after its delivery, later than %.1f", toldAt - deliveredAt, within)) }
        return problems
    }

    /// Any report of the view as hidden, or none at all (a view whose window never said it was shown is not known to be).
    static func hiddenProblems(_ visibility: Visibility) -> [String] {
        guard !visibility.isEmpty else { return ["the window never said whether the view was shown"] }
        return visibility.filter { !$0.isShown }.map { String(format: "the view was reported hidden at %.2f", $0.at) }
    }
}
#endif
