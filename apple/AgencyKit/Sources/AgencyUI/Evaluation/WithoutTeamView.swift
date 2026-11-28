#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The org's pull requests without a team, after the teams: why they count for no team, then each repository and the total. Every word is the
/// model's (`WithoutTeamReport`); this view only places them.
struct WithoutTeamView: View {
    let report: WithoutTeamReport

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.Evaluation.WithoutTeam.title).font(.title3.weight(.semibold)).wrapping()
            Text(Ja.Evaluation.WithoutTeam.lead).font(.subheadline).foregroundStyle(.secondary).wrapping()
            Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 6) {
                GridRow {
                    Text(Ja.Evaluation.WithoutTeam.repository)
                    Text(Ja.Evaluation.WithoutTeam.merged)
                    Text(Ja.Evaluation.WithoutTeam.byType)
                    Text(Ja.Evaluation.WithoutTeam.reverts)
                }
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                ForEach(report.rows) { row(for: $0, isTotal: false) }
                Divider().gridCellUnsizedAxes(.horizontal)
                row(for: report.total, isTotal: true)
            }
            .card()
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.Evaluation.WithoutTeam.title)
    }

    private func row(for row: WithoutTeamReport.Row, isTotal: Bool) -> some View {
        GridRow {
            Text(row.repo).font(.footnote.weight(isTotal ? .semibold : .regular)).wrapping()
            Text(row.merged).font(.footnote.monospacedDigit())
            Text(row.byType).font(.footnote).wrapping()
            Text(row.reverts).font(.footnote.monospacedDigit())
        }
    }
}
#endif
