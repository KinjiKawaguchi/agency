#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 成果 tab of a unit's page: the org's KPI numbers over the last 90 days (`web/src/pages/org-chart/ui/tabs/results`, `UnitResults`). The node has no numbers of a unit's own, so the tab says
/// that they are the org's. A number is entered on the outcomes page, not here. The numbers are business data: they are kept in memory only, and a plain cover goes over them whenever
/// the iPhone app is not in front, as on the outcomes page.
struct UnitResultsTab: View {
    let store: OutcomesStore
    let org: String
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                switch store.unitResults(of: org) {
                case .empty: UnitResultsEmpty()
                case .loading: heading; ResultsLoading()
                case .kpis(let rows): heading; ForEach(rows) { UnitResultsRow(row: $0) }
                case .failed(let reason): FailedRegion(what: Ja.UnitResults.title, why: reason) { Task { await store.refresh() } }
                case .signInEnded: signInEnded
                }
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling { await store.refresh() }
        .coveredWhenInactive()
    }

    private var heading: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.UnitResults.title).font(.headline)
            Text(Ja.UnitResults.scope).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    private var signInEnded: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
            Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
        }
    }
}

/// The org has no KPI: no heading, what the tab is and what puts numbers in it.
private struct UnitResultsEmpty: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Image(systemName: "chart.line.uptrend.xyaxis").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(Ja.UnitResults.emptyTitle).font(.headline).wrapping()
            Text(Ja.UnitResults.emptyText).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        .padding(.vertical, 8)
    }
}

/// While the first read is awaited: the values are bars, the heading above is real.
private struct ResultsLoading: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Placeholder label").font(.subheadline.weight(.semibold))
            Text("00,000").font(.title.weight(.bold))
            Text("Placeholder text that is as long as a line").font(.caption)
            Color.secondary.opacity(0.2).frame(height: 44)
        }
        .redacted(reason: .placeholder)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Loading.loading)
        .card()
    }
}

/// One KPI: its label, its latest number and when it was entered (or what is the matter with the number), and its course.
struct UnitResultsRow: View {
    let row: UnitResults.Row

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(row.label).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary).wrapping()
            if let betterWhen = row.betterWhen { Text(betterWhen).font(.caption).foregroundStyle(.secondary).wrapping() }
            KpiCourse(row: row, move: row.move)
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}

/// The movement from the baseline: its sentence, and the word that says whether it is the better way, coloured as the word says (the word is there so that colour is not the only sign).
private struct MoveLine: View {
    let move: UnitResults.Row.Move

    var body: some View {
        if let word = move.toneWord {
            (Text(move.sentence) + Text(" ") + Text(Ja.Outcomes.whole(word)).bold().foregroundStyle(move.tone == .better ? Color.green : Theme.danger)).font(.caption).foregroundStyle(.secondary).wrapping()
        } else {
            Text(move.sentence).font(.caption).foregroundStyle(.secondary).wrapping()
        }
    }
}

/// A KPI's latest number with the day it was entered, and its course: what the results tab and the goal tab draw of the owner's numbers.
struct KpiCourse: View {
    let row: UnitResults.Row
    /// How the number moved from the one before the period, between the number and its course; the goal tab leaves it out.
    var move: UnitResults.Row.Move?
    /// Whose numbers these are, above the number; the results tab says it once for all of them.
    var caption: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let sourceGap = row.sourceGap { Text(sourceGap).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            if let caption { Text(caption).font(.caption).foregroundStyle(.secondary) }
            figure
            if let move { MoveLine(move: move) }
            trend
        }
    }

    @ViewBuilder
    private var figure: some View {
        switch row.figure {
        case .latest(let value, let entered):
            Text(value).font(.title.weight(.bold)).lineLimit(2).minimumScaleFactor(0.6).wrapping()
            Text(entered).font(.caption).foregroundStyle(.secondary).wrapping()
        case .never:
            Text(Ja.UnitResults.noNumber).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .older(let lastNumber):
            Text(Ja.Outcomes.noNumber).font(.subheadline).foregroundStyle(.secondary).wrapping()
            Text(lastNumber).font(.caption).foregroundStyle(.secondary).wrapping()
        }
    }

    @ViewBuilder
    private var trend: some View {
        switch row.trend {
        case .none: EmptyView()
        case .chart(let layout):
            TrendView(layout: layout)
                .accessibilityHidden(false)
                .accessibilityElement()
                .accessibilityLabel(Ja.Outcomes.trend(row.label))
        case .list(let numbers):
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Array(numbers.enumerated()), id: \.offset) { _, number in
                    HStack {
                        Text(number.day).foregroundStyle(.secondary)
                        Spacer(minLength: 8)
                        Text(number.value)
                    }
                    .font(.caption)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Ja.Outcomes.listed)
        }
    }
}
#endif
