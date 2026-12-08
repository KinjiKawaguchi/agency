#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The funding card at phone width: a window with the node's forecast, one the node gave none of (an earlier release), and one whose reading is from before its reset. Nothing is wider
/// than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Funding card renderings", .serialized)
struct FundingCardSnapshotTests {
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    private func summary(_ windows: [String]) throws -> FundingSummary {
        let json = #"{"id":"max","label":"Max","kind":"subscription","windows":[\#(windows.joined(separator: ","))],"readAt":"2026-11-24T11:57:00Z"}"#
        return FundingSummary(funding: try JSONDecoder().decode(Funding.self, from: Data(json.utf8)), now: now)
    }

    private func page(_ source: FundingSummary) -> some View {
        FundingCard(source: source, now: now).padding(Theme.gutter).frame(maxWidth: .infinity, alignment: .leading)
    }

    @Test("a window with the node's forecast, one with none, and one read before its reset")
    func drawn() throws {
        let week = #"{"name":"sevenDay","lengthHours":168,"utilization":63,"resetsAt":"2026-11-30T00:00:00Z","forecast":{"fullAt":"2026-11-25T09:08:34Z","hasPace":true,"projectedAtReset":294,"status":"willRunOut"}}"#
        let five = #"{"name":"fiveHour","lengthHours":5,"utilization":42,"resetsAt":"2026-11-24T15:00:00Z"}"#
        let old = #"{"name":"fiveHour","lengthHours":5,"utilization":42,"resetsAt":"2026-11-24T10:00:00Z"}"#
        let states: [(String, FundingSummary)] = [
            ("funding-forecast", try summary([week, #"{"name":"fiveHour","lengthHours":5,"utilization":42,"resetsAt":"2026-11-24T15:00:00Z","forecast":{"fullAt":"2026-11-24T14:45:42Z","hasPace":true,"projectedAtReset":105,"status":"willRunOut"}}"#])),
            ("funding-no-forecast", try summary([#"{"name":"sevenDay","lengthHours":168,"utilization":63,"resetsAt":"2026-11-30T00:00:00Z"}"#, five])),
            ("funding-stale", try summary([week, old])),
        ]
        for (name, source) in states {
            for scheme in [ColorScheme.light, .dark] {
                let result = Snapshot.capture(name, page(source), scheme: scheme)
                #expect(!result.png.isEmpty)
                #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
            }
        }
    }
}
#endif
