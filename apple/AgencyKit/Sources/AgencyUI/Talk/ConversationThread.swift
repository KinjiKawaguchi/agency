#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What a conversation shows above its composer: who it is with, how it was read, and the messages. Every word is the store's or the glossary's;
/// this view only places them. A state, a time or a count is the node's, and a state it has not given is not drawn.
struct ConversationThread: View {
    let store: ConversationStore
    var onSendAgain: ((String) -> Void)?
    var onDiscard: ((String) -> Void)?
    /// Unfolds the earlier entries and takes the reader to the first of them.
    var onToFirst: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            header
            notices
            let thread = store.thread
            if store.hiddenCount > 0 { fold }
            ForEach(store.shownThread) { entry in
                MessageRow(entry: entry, line: store.stateLine(of: entry), isBusy: store.isSigning, onSendAgain: onSendAgain, onDiscard: onDiscard)
                    .id(entry.id)
            }
            if thread.isEmpty, store.answer != nil, !store.isBeingRead {
                Text(Ja.Talk.nothingWritten).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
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
    }

    private var header: some View {
        HStack(alignment: .top, spacing: Theme.spacing) {
            Face(label: store.label, kind: .agent)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    ExpandableTitle(text: store.label)
                    if let state = Ja.Talk.state(store.answer?.state?.rawValue) { Tag(text: state, color: .secondary) }
                }
                if let team = store.answer?.teamLabel { Text(Ja.Talk.team(team)).font(.footnote).foregroundStyle(.secondary).wrapping() }
            }
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var notices: some View {
        switch store.loading {
        case .failed(let reason) where store.answer == nil:
            FailedRegion(what: Ja.Talk.conversationWith(store.label), why: reason)
        case .idle, .loading:
            if store.answer == nil { ForEach(0..<2, id: \.self) { _ in SkeletonCard() } }
        case .loaded, .failed:
            EmptyView()
        }
        if store.answer?.state == .away {
            VStack(alignment: .leading, spacing: 2) {
                Text(Ja.Talk.awayTitle(store.label)).font(.footnote.weight(.semibold))
                Text(Ja.Talk.away).font(.footnote)
            }
            .foregroundStyle(Theme.warning)
            .accessibilityElement(children: .combine)
        }
        if store.isBeingRead { Text(Ja.Talk.reading).font(.footnote).foregroundStyle(.secondary).wrapping() }
        if store.isStale { Text(Ja.Talk.readFailed).font(.footnote).foregroundStyle(Theme.warning).wrapping() }
    }
}

/// One line of the thread: the owner's message on one side with where it stands, the agent's reply on the other, and for a message kept on this
/// device the buttons to send it again or let go of it.
struct MessageRow: View {
    let entry: ThreadEntry
    let line: String?
    /// A message is being signed: what a kept one offers waits, so that nothing is sent or put in the composer meanwhile.
    var isBusy = false
    var onSendAgain: ((String) -> Void)?
    var onDiscard: ((String) -> Void)?

    var body: some View {
        switch entry.content {
        case .item(.message(_, let at, let text, _, _)):
            ownerBubble(text: text, time: at.date, isFailed: false, kept: nil)
        case .item(.reply(_, let at, let text, _)):
            agentBubble(text: text, time: at.date)
        case .item(.held(_, let at, _)):
            agentBubble(text: Ja.Talk.held, time: at.date, isHeld: true)
        case .kept(let pending):
            ownerBubble(text: pending.text, time: pending.createdAt, isFailed: pending.isFinallyRefused, kept: pending)
        }
    }

    private func ownerBubble(text: String, time: Date, isFailed: Bool, kept: PendingMessage?) -> some View {
        VStack(alignment: .trailing, spacing: 4) {
            Text(text).font(.body).multilineTextAlignment(.leading).wrapping()
                .padding(10)
                .background(Color.accentColor.opacity(0.14), in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(isFailed ? Theme.danger : Color.clear, lineWidth: 1))
            if let line { Text(line).font(.caption).foregroundStyle(isFailed ? Theme.danger : .secondary).multilineTextAlignment(.trailing).wrapping() }
            Text(JaFormat.dateTime(time)).font(.caption2).foregroundStyle(.secondary)
            if let kept { keptButtons(kept) }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.leading, 40)
        .accessibilityElement(children: .contain)
    }

    private func agentBubble(text: String, time: Date, isHeld: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            // Plain text: a reply is never read as HTML, no link in it is fetched or opened, and what hides or reorders text is already `?`.
            Text(verbatim: text).font(.body).foregroundStyle(isHeld ? .secondary : .primary).multilineTextAlignment(.leading).wrapping()
                .padding(10)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
            Text(JaFormat.dateTime(time)).font(.caption2).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.trailing, 40)
    }

    @ViewBuilder
    private func keptButtons(_ pending: PendingMessage) -> some View {
        if pending.canSendAgain || pending.canDiscard {
            HStack(spacing: 8) {
                if pending.canSendAgain { Button(Ja.Outbox.sendAgain) { onSendAgain?(pending.id) } }
                if pending.canDiscard { Button(Ja.Outbox.discard, role: .destructive) { onDiscard?(pending.id) } }
            }
            .buttonStyle(.bordered)
            .font(.subheadline)
            .disabled(isBusy)
            if pending.canDiscard {
                Text(Ja.Talk.Kept.discardExplain).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.trailing).wrapping()
            }
        }
    }
}
#endif
