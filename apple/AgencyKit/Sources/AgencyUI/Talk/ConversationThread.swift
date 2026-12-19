#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What a conversation shows above its composer: who it is with, how it was read, and the messages. Every word is the store's or the glossary's;
/// this view only places them. A state, a time or a count is the node's, and a state it has not given is not drawn.
struct ConversationThread: View {
    let store: ConversationStore
    /// Shows the unit of the agent's team on the org screen (the link under the name); `nil` offers none.
    var onSeeInOrg: (() -> Void)?
    var onSendAgain: ((String) -> Void)?
    var onDiscard: ((String) -> Void)?
    var onWriteAgain: ((String) -> Void)?
    /// Goes to the list of agents; `nil` where it is beside the conversation.
    var onSeeAgents: (() -> Void)?
    var onHowToFix: (() -> Void)?
    /// Unfolds the earlier entries and takes the reader to the first of them.
    var onToFirst: (() -> Void)?
    /// The entries that came a moment ago, lit with a little of the accent for a moment. Under Reduce Motion none is.
    @State private var arrived: Set<String> = []
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header.padding(.bottom, Theme.spacing)
            notices
            let thread = store.thread
            if store.hiddenCount > 0 { fold }
            ForEach(store.shownThread) { entry in
                MessageRow(
                    entry: entry, agent: store.label, line: store.stateLine(of: entry), refusal: store.refusalLine(of: entry), isBusy: store.isSigning,
                    onSendAgain: onSendAgain, onDiscard: onDiscard, onWriteAgain: onWriteAgain, onSeeAgents: onSeeAgents, onHowToFix: onHowToFix
                )
                    .background(Color.accentColor.opacity(arrived.contains(entry.id) ? 0.14 : 0), in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                    .transition(.opacity)
                    .id(entry.id)
            }
            if thread.isEmpty, store.answer != nil, !store.isBeingRead {
                Text(Ja.Talk.nothingWritten).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
        }
        .moves(with: store.shownThread.map(\.id))
        .onChange(of: store.shownThread.map(\.id)) { previous, current in light(ThreadArrival.ids(from: previous, to: current)) }
    }

    /// Lights the entries that came, and lets the light fade out over about two seconds.
    private func light(_ ids: Set<String>) {
        guard !reducesMotion, !ids.isEmpty else { return }
        arrived.formUnion(ids)
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(400))
            withAnimation(.easeOut(duration: 1.4)) { arrived.subtract(ids) }
        }
    }

    /// The earlier entries are folded at the top: the newest show, and the rest are one tap away, or the first of them.
    private var fold: some View {
        HStack(spacing: 8) {
            Button(Ja.Talk.earlier(store.hiddenCount)) { store.showAll() }
            Button(Ja.Talk.toFirst) { onToFirst?() }
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
        .frame(maxWidth: .infinity)
    }

    /// Who the conversation is with: the agent's face with the ring of the state its team gives, their name, that state and the team in words, the link 組織で見る to its place on the org
    /// screen, and a hairline under it.
    private var header: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .center, spacing: Theme.spacing) {
                Face(label: store.label, kind: .agent, presence: store.presence, size: .large)
                VStack(alignment: .leading, spacing: 3) {
                    ExpandableTitle(text: store.label)
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        if let state = Ja.Talk.state(store.answer?.state?.rawValue) { Text(state) }
                        if let team = store.answer?.teamLabel { Text(Ja.Talk.team(team)).wrapping() }
                    }
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                }
            }
            // Not part of the combined name above: it is a button of its own.
            .accessibilityElement(children: .combine)
            if let onSeeInOrg {
                Button(action: onSeeInOrg) {
                    Text(Ja.Talk.seeInOrg).font(.subheadline).foregroundStyle(Color.accentColor).frame(minHeight: 44, alignment: .leading)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.bottom, Theme.spacing)
        .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
    }

    /// What the read and the agent say, each a thin rule at its left and never a box: the agent is not running, a read failed and the lines are the last ones read.
    @ViewBuilder
    private var notices: some View {
        if let reason = store.unreadableReason {
            FailedRegion(what: Ja.Talk.conversationWith(store.label), why: reason).padding(.top, Theme.spacing)
        } else if store.answer == nil {
            ForEach(0..<2, id: \.self) { _ in SkeletonCard().padding(.top, Theme.spacing) }
        }
        if store.answer?.state == .away {
            VStack(alignment: .leading, spacing: 2) {
                Text(Ja.Talk.awayTitle(store.label)).font(.footnote.weight(.semibold))
                Text(Ja.Talk.away).font(.footnote).wrapping()
            }
            .foregroundStyle(Theme.warning)
            .notice(Theme.warning)
            .accessibilityElement(children: .combine)
            .padding(.vertical, Theme.spacing)
        }
        if store.isBeingRead { Text(Ja.Talk.reading).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.top, Theme.spacing) }
        if store.isStale { Text(Ja.Talk.readFailed).font(.footnote).foregroundStyle(.secondary).wrapping().notice(Color.secondary).padding(.top, Theme.spacing) }
    }
}
#endif
