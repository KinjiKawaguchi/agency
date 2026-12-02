#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What the author wrote for a reader who knows nothing of the team, drawn in the body of the request in the style of the team's own text: the summary, the background and
/// the parts. The text is the author's: it is drawn as plain text, never as Markdown, never as a link, never as a control or in the app's own alert styles; only the headings
/// ("この判断の背景", "なぜ今") are the app's. A part of a kind the app does not know has already been left out where it was read.
struct ExplanationView: View {
    let explanation: Explanation
    /// Who wrote it, for the heading of its caution.
    let author: String
    /// 2 in a wide layout: small parts stand two to a row.
    var columns = 1

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !explanation.summary.isEmpty { Text(verbatim: explanation.summary).font(.body.weight(.semibold)).wrapping() }
            if !explanation.background.isEmpty { BackgroundBlock(background: explanation.background) }
            ForEach(Array(ExplanationFigures.rows(explanation.parts, columns: columns).enumerated()), id: \.offset) { _, row in
                HStack(alignment: .top, spacing: 12) {
                    ForEach(Array(row.enumerated()), id: \.offset) { _, part in PartBlock(part: part, author: author) }
                }
            }
        }
    }
}

/// What it is about, why now, what happens if nobody decides, and the words it uses: a heading of the app for each text the author wrote, and none for one left empty.
private struct BackgroundBlock: View {
    let background: Explanation.Background

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.InboxItem.explanationBackground).font(.footnote.weight(.bold)).foregroundStyle(.secondary)
            row(Ja.InboxItem.explanationAbout, background.about)
            row(Ja.InboxItem.explanationWhyNow, background.whyNow)
            row(Ja.InboxItem.explanationIfNobodyDecides, background.ifNobodyDecides)
            if !background.terms.isEmpty {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Ja.InboxItem.explanationTerms).font(.footnote.weight(.bold)).foregroundStyle(.secondary)
                    ForEach(Array(background.terms.enumerated()), id: \.offset) { _, term in
                        Text(verbatim: "\(term.term): \(term.meaning)").font(.subheadline).wrapping()
                    }
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Theme.hairline))
    }

    @ViewBuilder
    private func row(_ heading: String, _ text: String) -> some View {
        if !text.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text(heading).font(.footnote.weight(.bold)).foregroundStyle(.secondary)
                Text(verbatim: text).font(.subheadline).wrapping()
            }
        }
    }
}

/// One part of the catalog. Each is the author's, in a block of its own with its title (when it has one, and never a heading without text).
private struct PartBlock: View {
    let part: Explanation.Part
    let author: String

    var body: some View {
        switch part {
        case .text(let title, let text):
            block(title) { Text(verbatim: text).font(.subheadline).wrapping() }
        case .delta(let title, let rows):
            block(title) { DeltaRows(rows: rows) }
        case .table(let title, let columns, let rows, let recommended):
            block(title) { TableGrid(columns: columns, rows: rows, recommended: recommended) }
        case .bars(let title, let items, let decimals, let max, let unit):
            block(title) { BarRows(items: items, decimals: decimals, max: max, unit: unit) }
        case .checklist(let title, let items):
            block(title) { CheckRows(items: items) }
        case .caution(let text):
            block(Ja.InboxItem.explanationCaution(author: author)) { Text(verbatim: text).font(.subheadline).wrapping() }
        case .source(let text):
            Text(verbatim: text).font(.footnote).foregroundStyle(.secondary).wrapping()
        case .mock(let title, let html, let fallback):
            // A design's page the author made, in a frame of its own: where the app has no web view the words stand in its place.
            block(Ja.InboxItem.explanationMock(author: author)) {
                #if canImport(WebKit)
                MockFrame(title: title, page: html, fallback: fallback)
                #else
                VStack(alignment: .leading, spacing: 4) {
                    Text(verbatim: title).font(.subheadline.weight(.semibold)).wrapping()
                    Text(verbatim: fallback).font(.subheadline).wrapping()
                }
                #endif
            }
        }
    }

    private func block<Content: View>(_ title: String?, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title, !title.isEmpty { Text(verbatim: title).font(.footnote.weight(.bold)).foregroundStyle(.secondary).wrapping() }
            content()
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 12))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Theme.hairline))
    }
}

/// A change of numbers: what it is now and what it would be. Which way is good is the author's claim, drawn in a colour and never in the app's own alert styles.
private struct DeltaRows: View {
    let rows: [Explanation.DeltaRow]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                VStack(alignment: .leading, spacing: 2) {
                    // The label and the numbers on one line while they fit, and the numbers under the label when they do not (they may be long).
                    ViewThatFits(in: .horizontal) {
                        HStack(alignment: .firstTextBaseline, spacing: 8) { label(row); Spacer(minLength: 8); numbers(row).fixedSize() }
                        VStack(alignment: .leading, spacing: 2) { label(row); numbers(row).wrapping() }
                    }
                    if let effect = row.effect {
                        Text(effect == .better ? Ja.InboxItem.explanationEffectBetter : Ja.InboxItem.explanationEffectWorse).font(.caption).foregroundStyle(.secondary).wrapping()
                    }
                }
                .accessibilityElement(children: .combine)
            }
        }
    }

    private func label(_ row: Explanation.DeltaRow) -> some View {
        Text(verbatim: row.label).font(.subheadline).foregroundStyle(.secondary).wrapping()
    }

    private func numbers(_ row: Explanation.DeltaRow) -> some View {
        Text(verbatim: "\(row.from) → \(row.to)").font(.subheadline.monospacedDigit()).foregroundStyle(color(row.effect))
    }

    private func color(_ effect: Explanation.Effect?) -> Color {
        switch effect {
        case .better: .green
        case .worse: .orange
        case nil: .primary
        }
    }
}

/// The options side by side: the first column names the rows. The column the author recommends has its heading marked, which is the author's claim and not the app's
/// recommendation (that is the option's own).
private struct TableGrid: View {
    let columns: [String]
    let rows: [[String]]
    let recommended: Int?

    var body: some View {
        // The table as it is while it fits the width, and in a row that scrolls sideways when it does not.
        ViewThatFits(in: .horizontal) {
            grid
            ScrollView(.horizontal, showsIndicators: false) { grid }
        }
    }

    private var grid: some View {
        Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
            if recommended != nil {
                GridRow {
                    ForEach(Array(columns.enumerated()), id: \.offset) { index, _ in
                        Text(index == recommended ? Ja.InboxItem.explanationRecommended : "").font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
            GridRow {
                ForEach(Array(columns.enumerated()), id: \.offset) { index, column in
                    Text(verbatim: column).font(.footnote.weight(index == recommended ? .bold : .regular)).foregroundStyle(index == recommended ? Color.primary : .secondary)
                        .padding(.horizontal, 4).background(index == recommended ? Color.accentColor.opacity(0.14) : .clear, in: RoundedRectangle(cornerRadius: 4))
                }
            }
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                GridRow {
                    ForEach(Array(row.enumerated()), id: \.offset) { index, cell in
                        Text(verbatim: cell).font(.subheadline.monospacedDigit()).foregroundStyle(index == 0 ? .secondary : .primary).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
    }
}

private struct BarRows: View {
    /// The label and the number grow with the text size, so that a larger size does not cut them.
    @ScaledMetric(relativeTo: .footnote) private var labelWidth: CGFloat = 84
    @ScaledMetric(relativeTo: .footnote) private var numberWidth: CGFloat = 64
    let items: [Explanation.BarItem]
    let decimals: Int
    let max: Int?
    let unit: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(spacing: 8) {
                    Text(verbatim: item.label).font(.footnote).foregroundStyle(.secondary).frame(width: labelWidth, alignment: .leading)
                    GeometryReader { track in
                        ZStack(alignment: .leading) {
                            Capsule().fill(Theme.hairline.opacity(0.6))
                            Capsule().fill(Color.accentColor).frame(width: track.size.width * ExplanationFigures.fill(value: item.value, max: max, items: items))
                        }
                    }
                    .frame(height: 10)
                    Text(verbatim: ExplanationFigures.label(value: item.value, decimals: decimals, unit: unit)).font(.footnote.monospacedDigit()).frame(width: numberWidth, alignment: .trailing)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}

private struct CheckRows: View {
    let items: [Explanation.CheckItem]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Image(systemName: item.done ? "checkmark.square.fill" : "square").foregroundStyle(item.done ? Color.green : .secondary).accessibilityHidden(true)
                    (Text(verbatim: item.text) + Text(verbatim: item.done ? Ja.InboxItem.explanationDone : Ja.InboxItem.explanationTodo).foregroundColor(.secondary))
                        .font(.subheadline).wrapping()
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
#endif
