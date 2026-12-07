import AgencyKit
import AgencyModel
import AgencyUI
import SwiftUI

/// The current home node and the others this device knows, with the way to go to one, add one, and forget one.
/// Switching keeps the sign-in, the key and the choices of the node left; forgetting removes them, after the node has been told
/// to stop its notifications. Only a node the owner added is forgotten here: one the current node names comes back from it.
struct HomeNodeSwitcherSections: View {
    let homeNode: HomeNodeURL
    let nodes: any HomeNodeSwitching
    let onSwitch: (HomeNodeURL) -> Void
    let onStopPush: (HomeNodeURL) async -> Bool
    @State private var isAdding = false
    @State private var forgetting: HomeNodeEntry?
    @State private var cannotStopPush: HomeNodeEntry?
    @State private var isStoppingPush = false
    /// What the owner was told of the kept decisions by the confirmation or the alert that is open.
    @State private var told: KeptForForget = .none

    var body: some View {
        SettingsBlock(heading: Ja.HomeNodes.current) {
            SettingsLine {
                Label { Text(homeNode.host).textSelection(.enabled).lineLimit(2).truncationMode(.middle) } icon: { Image(systemName: "checkmark.circle.fill") }
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        SettingsBlock(heading: Ja.HomeNodes.others, footer: Ja.HomeNodes.switchHint) {
            if nodes.others.isEmpty {
                SettingsLine { Text(Ja.HomeNodes.none).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading) }
            }
            ForEach(nodes.others, id: \.url.url) { entry in
                SettingsLine {
                    HStack(spacing: 10) {
                        Button { onSwitch(entry.url) } label: { row(entry) }
                            .buttonStyle(.plain)
                            .disabled(isStoppingPush)
                            .contextMenu { if entry.source == .added { forgetButton(entry) } }
                        // A hidden swipe belongs to a list; here the way to forget a node the owner added is in sight.
                        if entry.source == .added { forgetButton(entry).buttonStyle(.plain).foregroundStyle(Color.red).disabled(isStoppingPush) }
                    }
                }
            }
            SettingsLine { Button(Ja.HomeNodes.add) { isAdding = true }.buttonStyle(.plain).foregroundStyle(Color.accentColor).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading) }
            if isStoppingPush {
                SettingsLine { HStack { ProgressView(); Text(Ja.HomeNodes.working).foregroundStyle(.secondary) } }
            }
        }
        .sheet(isPresented: $isAdding) {
            AddHomeNodeSheet { node, label in nodes.add(node, label: label) }
        }
        .confirmationDialog(Ja.HomeNodes.forget, isPresented: Binding(get: { forgetting != nil }, set: { if !$0 { forgetting = nil } }), titleVisibility: .visible, presenting: forgetting) { entry in
            Button(Ja.HomeNodes.forgetConfirm(kept: told), role: .destructive) { forget(entry) }
        } message: { entry in
            Text(Ja.HomeNodes.forgetMessage(entry.url.host, kept: told))
        }
        .alert(Ja.HomeNodes.stopFailedTitle, isPresented: Binding(get: { cannotStopPush != nil }, set: { if !$0 { cannotStopPush = nil } }), presenting: cannotStopPush) { entry in
            Button(Ja.HomeNodes.forgetAnyway(kept: told), role: .destructive) { forgetOrAskAgain(entry) }
            Button(Ja.HomeNodes.cancel, role: .cancel) {}
        } message: { entry in
            Text(Ja.HomeNodes.stopFailedMessage(entry.url.host, kept: told))
        }
    }

    private func forgetButton(_ entry: HomeNodeEntry) -> some View {
        Button(Ja.HomeNodes.forget, role: .destructive) { ask(entry) }
    }

    /// Opens the confirmation with what is kept for the node now, which is what the owner is then told.
    private func ask(_ entry: HomeNodeEntry) {
        told = nodes.kept(forgetting: entry.url)
        forgetting = entry
    }

    /// The node is told first, while its sign-in is still here; when it cannot be told, the owner decides.
    private func forget(_ entry: HomeNodeEntry) {
        isStoppingPush = true
        Task {
            let isStopped = await onStopPush(entry.url)
            isStoppingPush = false
            if isStopped {
                forgetOrAskAgain(entry)
            } else {
                told = nodes.kept(forgetting: entry.url)
                cannotStopPush = entry
            }
        }
    }

    /// Forgets the node, unless what is kept for it changed since the owner was told (a decision made, or one taken by the node, in between): then the
    /// confirmation is asked again with what is kept now, and nothing is deleted.
    private func forgetOrAskAgain(_ entry: HomeNodeEntry) {
        guard !nodes.forget(entry.url, confirmed: told) else { return }
        Task { @MainActor in ask(entry) }
    }

    private func row(_ entry: HomeNodeEntry) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(entry.label).foregroundStyle(.primary).fixedSize(horizontal: false, vertical: true)
            Text(entry.url.host).font(.footnote).foregroundStyle(.secondary).lineLimit(2).truncationMode(.middle)
            if entry.source == .configured {
                Text(Ja.HomeNodes.configured).font(.caption).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}
