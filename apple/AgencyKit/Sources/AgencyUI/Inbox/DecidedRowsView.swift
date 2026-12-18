#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the owner decided lately: a card for each, saying what was chosen. Nothing says how far a decision has got; a decision that did not get through says
/// so, with the reason as it was given. One that may still get through has the button that sends it again; one the node received and refused for good has only the
/// button that discards it, since sending it again would be refused again. While the sign-in is gone nothing is sent: the group says so once at its head, or the row
/// does when it stands alone (`DecidedPause`).
struct DecidedRowsView: View {
    let rows: [DecidedRow]
    let failure: String?
    let now: Date
    var isSignInEnded = false
    let onSendAgain: (String) -> Void
    let onDiscard: (String) -> Void
    /// Opens a decision the node lists, to read it; `nil` draws the rows as lines only. A decision kept on this device and not yet taken is not the node's to read, so it has no press.
    var onOpen: ((String) -> Void)?
    var words = ""

    var body: some View {
        let pause = DecidedPause(isSignInEnded: isSignInEnded, rows: rows)
        VStack(alignment: .leading, spacing: 8) {
            if let failure {
                Text(Ja.Recent.unavailable(failure)).font(.footnote).foregroundStyle(Theme.danger).wrapping()
            }
            if let head = pause.headLine {
                Text(head).font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            ForEach(rows) { row in
                VStack(alignment: .leading, spacing: 6) {
                    if let onOpen, !row.isKept {
                        Button { onOpen(row.id) } label: { summary(row) }.buttonStyle(.plain)
                    } else {
                        summary(row)
                    }
                    ForEach(Array(row.details(at: now, pause: pause).enumerated()), id: \.offset) { _, detail in
                        switch detail {
                        case .said(let text): Text(text).font(.footnote).foregroundStyle(.secondary).wrapping()
                        case .reason(let text): Text(text).font(.caption).foregroundStyle(.secondary).wrapping()
                        }
                    }
                    if case .failed(_, let canSendAgain, let canDiscard) = row.outcome {
                        HStack(spacing: 8) {
                            if canSendAgain { Button(Ja.InboxItem.resend) { onSendAgain(row.id) }.buttonStyle(.borderedProminent) }
                            if canDiscard { Button(Ja.InboxItem.discard, role: .destructive) { onDiscard(row.id) }.buttonStyle(.bordered) }
                        }
                        .font(.footnote)
                    }
                }
                .card()
                .accessibilityElement(children: .contain)
            }
        }
    }

    /// The time, the title and what was chosen: the part of a row that opens the decision.
    private func summary(_ row: DecidedRow) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                if row.isFailed { Tag(text: Ja.InboxItem.decidedFailed, color: Theme.warning) }
                Spacer(minLength: 0)
                Text(Ago.text(from: row.at, now: now)).font(.caption).foregroundStyle(.secondary)
            }
            Text(InboxHighlight.text(row.title, words: words)).font(.subheadline.weight(.semibold)).lineLimit(2).wrapping()
            if let line = row.line { Text(InboxHighlight.text(line, words: words)).font(.footnote).foregroundStyle(.secondary).lineLimit(3).wrapping() }
        }
        .contentShape(Rectangle())
    }
}
#endif
