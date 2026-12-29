#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The sheet of one held change's approval. It scrolls, so that a long change is read whole before Approve.
struct HeldApprovalSheet: View {
    let content: HeldApprovalContent

    var body: some View {
        ScrollView { content }
            // A Mac sheet takes its size from what it holds, and a scrolled column of text says none of its own.
            #if os(macOS)
            .frame(width: 420)
            .frame(minHeight: 420)
            #endif
            .presentationDetents([.medium, .large])
            .roundSheet()
    }
}

/// The approval of one held change: every field of it as the root's node holds it, and Approve, which asks for Face ID and signs exactly those fields.
struct HeldApprovalContent: View {
    let opened: HeldApprovalStore.Opened
    let onConfirm: () -> Void
    let onRetry: () -> Void
    let onClose: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.HeldApproval.title).font(.title3.weight(.semibold)).wrapping().accessibilityAddTraits(.isHeader)
            step
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private var step: some View {
        switch opened.step {
        case .reading:
            ProgressView(Ja.HeldApproval.reading).frame(maxWidth: .infinity)
            closeButton(Ja.HeldApproval.cancel)
        case .confirm(let terms):
            change(terms)
            Button(action: onConfirm) { Text(Ja.HeldApproval.confirm).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
            closeButton(Ja.HeldApproval.cancel)
        case .sending(let terms):
            change(terms)
            ProgressView(Ja.HeldApproval.sending).frame(maxWidth: .infinity)
        case .signed(let approved):
            Text(Ja.HeldApproval.signed(version: approved.version, org: opened.item.org)).font(.subheadline).wrapping().notice(Theme.good)
            closeButton(Ja.HeldApproval.close)
        case .failed(let reason):
            Label(reason, systemImage: "exclamationmark.triangle.fill").font(.subheadline).wrapping().notice(Theme.danger)
            Button(action: onRetry) { Text(Ja.HeldApproval.retry).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
            closeButton(Ja.HeldApproval.close)
        }
    }

    /// The app's sentence for the change, then every field the approval names, whole: a long key or name wraps and is never cut.
    @ViewBuilder
    private func change(_ terms: HeldApprovalTerms) -> some View {
        Text(opened.item.what).font(.headline).wrapping()
        Text(Ja.HeldApproval.lead).font(.subheadline).wrapping()
        VStack(alignment: .leading, spacing: 8) {
            ForEach(HeldApprovalLine.all(of: terms, org: opened.item.org)) { line in
                VStack(alignment: .leading, spacing: 2) {
                    Text(line.name).font(.caption).foregroundStyle(.secondary).wrapping()
                    Text(line.value).font(.subheadline).textSelection(.enabled).wrapping()
                }
                .accessibilityElement(children: .combine)
            }
        }
        .card()
        Text(Ja.HeldApproval.life).font(.footnote).foregroundStyle(.secondary).wrapping()
    }

    private func closeButton(_ words: String) -> some View {
        Button(action: onClose) { Text(words).font(.headline).frame(maxWidth: .infinity) }
            .buttonStyle(.bordered)
            .controlSize(.large)
    }
}

extension View {
    /// The sheet of the held change that is open, over whatever screen lists the changes: it stays while an approval is on its way.
    func heldApprovalSheet(_ store: HeldApprovalStore?) -> some View {
        sheet(item: Binding(get: { store?.opened }, set: { if $0 == nil { store?.close() } })) { opened in
            HeldApprovalSheet(content: HeldApprovalContent(
                opened: opened, onConfirm: { Task { await store?.confirm() } }, onRetry: { Task { await store?.open(opened.item) } }, onClose: { store?.close() }
            ))
            .interactiveDismissDisabled(store?.isSending == true)
        }
    }
}
#endif
