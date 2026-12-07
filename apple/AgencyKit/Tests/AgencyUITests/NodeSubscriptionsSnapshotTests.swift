#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The subscriptions on the home node's page of the settings, drawn from made-up sources, offscreen and never in an app: before the node has answered, a node that gives none, two
/// sources (one with both windows, one whose usage the node could not read), a read that failed, and a refresh that failed over what was shown, light and dark. The checks say that
/// each fits the phone's width; with `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The home node's subscriptions, rendered", .serialized)
struct NodeSubscriptionsSnapshotTests {
    private let now = UIFixtures.now

    private var sources: [Funding] {
        try! JSONDecoder().decode([Funding].self, from: Data((
            #"[{"id":"s1","label":"Team plan","kind":"subscription","readAt":"2026-11-24T14:50:00Z","windows":["#
                + #"{"name":"fiveHour","lengthHours":5,"utilization":74,"resetsAt":"2026-11-24T17:00:00Z"},"#
                + #"{"name":"sevenDay","lengthHours":168,"utilization":30,"resetsAt":"2026-11-28T12:00:00Z"}]},"#
                + #"{"id":"s2","label":"Personal plan","kind":"subscription","windows":[]}]"#
        ).utf8))
    }

    private func draw(_ name: String, _ reading: Reading<[Funding], String>, scheme: ColorScheme) {
        let summaries = reading.whole.map { $0.map { FundingSummary(funding: $0, now: now) } }
        let view = NodeSubscriptionsContent(reading: reading, summaries: summaries, now: now, onTryAgain: {})
        let result = Snapshot.capture(name, view, scheme: scheme)
        #expect(!result.png.isEmpty)
        #expect(result.size.width == Snapshot.phoneWidth, "\(name) is wider than the phone")
    }

    @Test("every state fits the phone, light and dark", arguments: [ColorScheme.light, .dark])
    func states(scheme: ColorScheme) {
        draw("node-subscriptions-loading", .loading, scheme: scheme)
        draw("node-subscriptions-none", .complete([]), scheme: scheme)
        draw("node-subscriptions-two", .complete(sources), scheme: scheme)
        draw("node-subscriptions-failed", .unreadable(failures: [ReadFailure(why: "HTTP 500")]), scheme: scheme)
        draw("node-subscriptions-refresh-failed", .complete(sources, refreshFailed: "HTTP 503"), scheme: scheme)
    }
}
#endif
