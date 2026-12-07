#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What is about to be sent, once more, before it is signed: the request, what was chosen or written, and that it cannot be taken back once signed. The checkbox
/// stops the confirmation from coming again; the setting brings it back.
struct ConfirmSheet: View {
    let summary: ConfirmationSummary
    @Binding var skipsNext: Bool
    let onSend: () -> Void
    let onCancel: () -> Void
    @Environment(\.keyProtection) private var protection

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.InboxItem.confirmTitle).font(.title3.bold()).wrapping()
            VStack(alignment: .leading, spacing: 4) {
                Text(summary.title).font(.headline).wrapping()
                Text(summary.place).font(.footnote).foregroundStyle(.secondary)
                if !summary.line.isEmpty { Text(summary.line).font(.body).wrapping() }
                if let note = summary.note { Text(Ja.InboxItem.note(note)).font(.footnote).foregroundStyle(.secondary).wrapping() }
            }
            .card()
            Text(Ja.InboxItem.confirmHint(protection)).font(.footnote).foregroundStyle(.secondary).wrapping()
            Button { skipsNext.toggle() } label: {
                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: skipsNext ? "checkmark.square.fill" : "square").font(.title3).foregroundStyle(skipsNext ? Color.accentColor : .secondary)
                    Text(Ja.InboxItem.confirmSkip).font(.subheadline).multilineTextAlignment(.leading).wrapping()
                }
                .frame(minHeight: 44)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(skipsNext ? .isSelected : [])
            Button(action: onSend) { Text(Ja.InboxItem.confirmSend).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent).controlSize(.large)
            Button(action: onCancel) { Text(Ja.InboxItem.confirmCancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered).controlSize(.large)
        }
        .padding(Theme.gutter)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.InboxItem.confirmLabel)
    }
}
#endif
