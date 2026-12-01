#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the owner decided lately: a card for each, saying what was chosen. Nothing says how far a decision has got; a decision that did not get through says
/// so, with the reason as it was given. One that may still get through has the button that sends it again; one the node received and refused for good has only the
/// button that discards it, since sending it again would be refused again.
struct DecidedRowsView: View {
    let rows: [DecidedRow]
    let failure: String?
    let now: Date
    let onSendAgain: (String) -> Void
    let onDiscard: (String) -> Void
    var words = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let failure {
                Text(Ja.Recent.unavailable(failure)).font(.footnote).foregroundStyle(Theme.danger).wrapping()
            }
            ForEach(rows) { row in
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 8) {
                        if row.isFailed { Tag(text: Ja.InboxItem.decidedFailed, color: Theme.warning) }
                        Spacer(minLength: 0)
                        Text(Ago.text(from: row.at, now: now)).font(.caption).foregroundStyle(.secondary)
                    }
                    Text(InboxHighlight.text(row.title, words: words)).font(.subheadline.weight(.semibold)).lineLimit(2).wrapping()
                    if let line = row.line { Text(InboxHighlight.text(line, words: words)).font(.footnote).foregroundStyle(.secondary).lineLimit(3).wrapping() }
                    if case .failed(let reason, let canSendAgain, let canDiscard) = row.outcome {
                        if canDiscard {
                            Text(Ja.InboxItem.decidedRefused).font(.footnote).foregroundStyle(.secondary).wrapping()
                        } else if let waiting = row.waitingLine(at: now) {
                            Text(waiting).font(.footnote).foregroundStyle(.secondary).wrapping()
                        }
                        if let reason { Text(reason).font(.caption).foregroundStyle(.secondary).wrapping() }
                        if canDiscard { Text(Ja.InboxItem.discardNote).font(.footnote).foregroundStyle(.secondary).wrapping() }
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
}
#endif
