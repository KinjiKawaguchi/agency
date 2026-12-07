#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// A KPI of the results tab with the way that is better and its movement from the baseline, drawn from made-up numbers, offscreen and never in an app: a rise that is good, a rise that is bad,
/// a fall, a number that did not move, and a KPI that does not say which way is better, light and dark. The checks say that each fits the phone's width; with `AGENCY_SNAPSHOT_DIR` set each
/// leaves a PNG to look at.
@MainActor
@Suite("The results tab's movement, rendered", .serialized)
struct ResultsMovementCaptureTests {
    private func row(_ label: String, goodWhen: String, before: Double, latest: Double) throws -> UnitResults.Row {
        let json = """
        {"kpi":{"id":"\(label)","label":"\(label)","kind":"business","unit":"count","goodWhen":"\(goodWhen)"},
         "before":{"kpi":"k","date":"2026-10-31","value":\(before),"source":{"kind":"manual"},"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"owner"},
         "points":[{"kpi":"k","date":"2026-11-01","value":\(before),"source":{"kind":"manual"},"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"owner"},
                   {"kpi":"k","date":"2026-11-20","value":\(latest),"source":{"kind":"manual"},"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"owner"}]}
        """
        let card = KpiCard(series: try JSONDecoder().decode(KpiSeries.self, from: Data(json.utf8)), until: "2026-11-29")
        return UnitResults.Row(card: card, from: "2026-09-01", until: "2026-11-29")
    }

    @Test("every movement fits the phone, light and dark", arguments: [ColorScheme.light, .dark])
    func movements(scheme: ColorScheme) throws {
        let rows = [
            try row("Signups (higher is better)", goodWhen: "higher", before: 40, latest: 52),
            try row("Response time (lower is better)", goodWhen: "lower", before: 40, latest: 52),
            try row("Churn (lower is better, fell)", goodWhen: "lower", before: 40, latest: 31),
            try row("Orders (unchanged)", goodWhen: "higher", before: 40, latest: 40),
            try row("Visits (no way is better)", goodWhen: "sideways", before: 40, latest: 52),
        ]
        let view = VStack(alignment: .leading, spacing: 12) { ForEach(rows) { UnitResultsRow(row: $0) } }
        let result = Snapshot.capture("results-movement", view, scheme: scheme)
        #expect(!result.png.isEmpty && result.size.width == Snapshot.phoneWidth)
    }
}
#endif
