#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The sheet a signature card opens. It scrolls, so that a change the card only starts is read whole.
struct RootChangeSheet: View {
    let item: RootChangeNotice.Item
    let now: Date
    let onClose: () -> Void

    var body: some View {
        ScrollView { RootChangeContent(item: item, now: now, onClose: onClose) }
            // A Mac sheet takes its size from what it holds, and a scrolled column of text says none of its own.
            #if os(macOS)
            .frame(width: 420)
            .frame(minHeight: 420)
            #endif
            .presentationDetents([.medium, .large])
            .roundSheet()
    }
}

/// One change that waits for the root key: all it changes, and the command that signs it, which can be copied.
struct RootChangeContent: View {
    let item: RootChangeNotice.Item
    let now: Date
    let onClose: () -> Void
    @State private var isCopied = false

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            HStack(spacing: 8) {
                PlaceTag(text: item.org)
                Spacer(minLength: 0)
                if let at = item.receivedAt { Text(Ago.text(from: at, now: now)).font(.caption).foregroundStyle(.secondary) }
            }
            Text(Ja.Inbox.orgChange).font(.title3.weight(.semibold)).wrapping().accessibilityAddTraits(.isHeader)
            Text(item.what).font(.body).textSelection(.enabled).wrapping()
            Text(Ja.Inbox.signRun).font(.subheadline).foregroundStyle(.secondary).wrapping()
            HStack(spacing: Theme.spacing) {
                Text(RootChangeNotice.command).font(.body.monospaced()).textSelection(.enabled).wrapping()
                Spacer(minLength: 0)
                Button(Ja.Inbox.copy) {
                    Pasteboard.copy(RootChangeNotice.command)
                    isCopied = true
                }
                .buttonStyle(.bordered)
            }
            .card()
            if isCopied { Text(Ja.Inbox.copied).font(.footnote).foregroundStyle(.secondary).wrapping() }
            Button(action: onClose) { Text(Ja.Desk.close).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .controlSize(.large)
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
#endif
