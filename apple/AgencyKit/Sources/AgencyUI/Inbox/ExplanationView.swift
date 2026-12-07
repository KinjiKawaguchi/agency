#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What the author wrote for a reader who knows nothing of the team, drawn in the body of the request in the style of the team's own text: the summary, the background and
/// the parts. The text is the author's: every free text of it (the summary, the background, the title and the text of a part, a cell, a checklist item, a caution, a source) is
/// drawn through `AuthoredText`, as written and never as Markdown, so that a web address in it is a link to the default browser outside the app and can be selected and copied;
/// the labels of a change and of bars, and a mock's page, are drawn with no link. It is never a control or in the app's own alert styles; only the headings ("この判断の背景",
/// "なぜ今") are the app's. A part of a kind the app does not know has already been left out where it was read.
struct ExplanationView: View {
    let explanation: Explanation
    /// Who wrote it, for the heading of its caution.
    let author: String
    /// 2 in a wide layout: small parts stand two to a row.
    var columns = 1

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !explanation.summary.isEmpty { AuthoredText(text: explanation.summary).font(.body.weight(.semibold)).wrapping() }
            if !explanation.background.isEmpty { BackgroundBlock(background: explanation.background) }
            ForEach(Array(ExplanationFigures.rows(explanation.parts, columns: columns).enumerated()), id: \.offset) { _, row in
                HStack(alignment: .top, spacing: 12) {
                    ForEach(Array(row.enumerated()), id: \.offset) { _, part in PartBlock(part: part, author: author) }
                }
            }
        }
        .textSelection(.enabled)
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
                        AuthoredText(text: "\(term.term): \(term.meaning)").font(.subheadline).wrapping()
                    }
                }
            }
        }
        .card()
    }

    @ViewBuilder
    private func row(_ heading: String, _ text: String) -> some View {
        if !text.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text(heading).font(.footnote.weight(.bold)).foregroundStyle(.secondary)
                AuthoredText(text: text).font(.subheadline).wrapping()
            }
        }
    }
}

/// One part of the catalog. Each is the author's, in a block of its own with its title (when it has one, and never a heading without text).
struct PartBlock: View {
    let part: Explanation.Part
    let author: String
    /// A table that does not fit the width stands as one block for each row, with its column names beside the cells, in place of a row that scrolls sideways.
    var stacksTables = false

    var body: some View {
        switch part {
        case .text(let title, let text, let tone):
            authoredBlock(title) { AuthoredText(text: text).font(.subheadline).toned(tone).wrapping() }
        case .delta(let title, let rows):
            authoredBlock(title) { DeltaRows(rows: rows) }
        case .table(let title, let columns, let rows, let recommended, let tones):
            authoredBlock(title) { TableGrid(columns: columns, rows: rows, recommended: recommended, tones: tones, stacks: stacksTables) }
        case .bars(let title, let items, let decimals, let max, let unit):
            authoredBlock(title) { BarRows(items: items, decimals: decimals, max: max, unit: unit) }
        case .checklist(let title, let items):
            authoredBlock(title) { CheckRows(items: items) }
        case .caution(let text):
            block(Ja.InboxItem.explanationCaution(author: author)) { AuthoredText(text: text).font(.subheadline).wrapping() }
        case .source(let text):
            AuthoredText(text: text).font(.footnote).foregroundStyle(.secondary).wrapping()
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

    /// A block under a heading of the app (the caution's, the mock's): no link in it but the author's own.
    private func block<Content: View>(_ title: String?, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title, !title.isEmpty { Text(verbatim: title).font(.footnote.weight(.bold)).foregroundStyle(.secondary).wrapping() }
            content()
        }
        .card()
    }

    /// A block under the author's own title, which is the author's text like the rest of the part.
    private func authoredBlock<Content: View>(_ title: String?, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title, !title.isEmpty { AuthoredText(text: title).font(.footnote.weight(.bold)).foregroundStyle(.secondary).wrapping() }
            content()
        }
        .card()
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
    var tones: [Explanation.CellTone] = []
    var stacks = false

    /// How the node says the cell of a row and a column stands, or none.
    private func tone(row: Int, column: Int) -> Explanation.Tone? {
        tones.first { $0.row == row && $0.column == column }?.tone
    }

    var body: some View {
        // The table as it is while it fits the width, and when it does not, a block for each row or a row that scrolls sideways.
        ViewThatFits(in: .horizontal) {
            grid
            if stacks { stacked } else { ScrollView(.horizontal, showsIndicators: false) { grid } }
        }
    }

    /// One block for each row: its first cell names it, and each other cell stands under the name of its column.
    private var stacked: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(rows.enumerated()), id: \.offset) { at, row in
                VStack(alignment: .leading, spacing: 4) {
                    if let first = row.first { AuthoredText(text: first).font(.subheadline.weight(.semibold)).toned(tone(row: at, column: 0)).wrapping() }
                    ForEach(Array(row.enumerated().dropFirst()), id: \.offset) { index, cell in
                        VStack(alignment: .leading, spacing: 0) {
                            if index < columns.count { AuthoredText(text: columns[index]).font(.caption).foregroundStyle(.secondary).wrapping() }
                            AuthoredText(text: cell).font(.subheadline.monospacedDigit()).toned(tone(row: at, column: index)).wrapping()
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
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
                    AuthoredText(text: column).font(.footnote.weight(index == recommended ? .bold : .regular)).foregroundStyle(index == recommended ? Color.primary : .secondary)
                        .padding(.horizontal, 4).background(index == recommended ? Color.accentColor.opacity(0.14) : .clear, in: Theme.controlCorner)
                }
            }
            ForEach(Array(rows.enumerated()), id: \.offset) { at, row in
                GridRow {
                    ForEach(Array(row.enumerated()), id: \.offset) { index, cell in
                        AuthoredText(text: cell).font(.subheadline.monospacedDigit()).foregroundStyle(index == 0 ? .secondary : .primary).toned(tone(row: at, column: index)).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
    }
}

extension View {
    /// How a text or a cell stands, as the node says it: `warn` is amber and bold (so that it is not told by colour alone), `good` is green, and none is as it was drawn.
    @ViewBuilder
    func toned(_ tone: Explanation.Tone?) -> some View {
        switch tone {
        case .warn: bold().foregroundStyle(Theme.warning)
        case .good: foregroundStyle(Theme.good)
        case nil: self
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
                            RoundedRectangle(cornerRadius: Theme.barCorner).fill(Theme.hairline.opacity(0.6))
                            RoundedRectangle(cornerRadius: Theme.barCorner).fill(Color.accentColor).frame(width: track.size.width * ExplanationFigures.fill(value: item.value, max: max, items: items))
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
                    AuthoredText(text: item.text, trailing: item.done ? Ja.InboxItem.explanationDone : Ja.InboxItem.explanationTodo).font(.subheadline).wrapping()
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
#endif
