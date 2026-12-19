#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// One entry of the thread, flat as on the web: the face of who wrote it, who and when, the words (an agent's reply as simple Markdown, the owner's as written), and under them where a message of the owner's stands. A hairline
/// separates entries (dashed for one kept on this device), the owner's own are marked by a rule at their left, and a message the node refused or let expire, or one
/// refused for good here, says so in a rule of the warning colour. For a message kept on this device the buttons send it again or let go of it.
struct MessageRow: View {
    let entry: ThreadEntry
    /// The agent the conversation is with: it wrote every reply.
    let agent: String
    let line: String?
    /// What the node refused the message for, when it did or let it expire: its sentence and its one next step.
    var refusal: RefusalLine?
    /// A message is being signed: what a kept one offers waits, so that nothing is sent or put in the composer meanwhile.
    var isBusy = false
    var onSendAgain: ((String) -> Void)?
    var onDiscard: ((String) -> Void)?
    /// Puts the words of a message the node refused or let expire back into the composer.
    var onWriteAgain: ((String) -> Void)?
    /// Goes to the agents there are to talk to; `nil` where the list is already beside the conversation.
    var onSeeAgents: (() -> Void)?
    /// Opens the way to fix a key the team does not take; `nil` offers none.
    var onHowToFix: (() -> Void)?

    var body: some View {
        switch entry.content {
        case .item(.message(_, let at, let text, _, _)):
            owner(text: text, time: at.date, kept: nil)
        case .item(.reply(let item)):
            reply(item.at.date, note: item.isWrittenAgain ? Ja.Talk.writtenAgain : nil) {
                // Simple Markdown, as the web draws a reply: only the blocks `MarkdownBlock` knows, code in monospace, HTML as text, links as `LinkedText` allows, selectable.
                SafeMarkdownView(document: item.text)
            }
        case .item(.held(_, let at, _)):
            reply(at.date) { held }
        case .kept(let pending):
            owner(text: pending.text, time: pending.createdAt, kept: pending)
        }
    }

    private func owner(text: String, time: Date, kept: PendingMessage?) -> some View {
        entryLayout(who: Ja.Talk.youWrote, time: time, face: Face(label: Ja.Talk.youWrote, kind: .human, size: .small), isOwners: true, isKept: kept != nil) {
            AuthoredText(text: text).font(.body).multilineTextAlignment(.leading).wrapping()
            if let refusal { refused(refusal) } else if let line { status(line) }
            if let kept { keptButtons(kept) }
        }
    }

    private func reply<Words: View>(_ time: Date, note: String? = nil, @ViewBuilder words: () -> Words) -> some View {
        entryLayout(who: Ja.Talk.replyFrom(agent), time: time, note: note, face: Face(label: agent, kind: .agent, size: .small), isOwners: false, isKept: false, content: words)
    }

    private func entryLayout<Content: View>(
        who: String, time: Date, note: String? = nil, face: Face, isOwners: Bool, isKept: Bool, @ViewBuilder content: () -> Content
    ) -> some View {
        HStack(alignment: .top, spacing: 10) {
            face
            VStack(alignment: .leading, spacing: 2) {
                head(who: who, time: time, note: note)
                content()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contextMenu { copyButton }
        }
        .padding(.vertical, 14)
        .padding(.leading, isOwners ? Theme.rowInset : 0)
        .overlay(alignment: .leading) { if isOwners { Theme.gaugeFrame.frame(width: 2) } }
        .overlay(alignment: .bottom) { EntryDivider(isDashed: isKept) }
        .accessibilityElement(children: .contain)
    }

    /// Who wrote it and when; a reply the agent wrote again adds its note after the time, in the secondary colour. It stays on the line while it fits, and when it does
    /// not (the iPhone) it goes on the line under, whole: it is never cut.
    @ViewBuilder
    private func head(who: String, time: Date, note: String?) -> some View {
        // The name and the time stand on one line while they fit; at large text sizes the time goes under the name, and the name wraps whole instead of being cut.
        let whoAndWhen = ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(who).font(.subheadline.weight(.semibold)).lineLimit(1)
                Text(JaFormat.dateTime(time)).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(who).font(.subheadline.weight(.semibold)).wrapping()
                Text(JaFormat.dateTime(time)).font(.caption).foregroundStyle(.secondary).wrapping()
            }
        }
        if let note {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    whoAndWhen
                    Text(note).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                VStack(alignment: .leading, spacing: 2) {
                    whoAndWhen
                    Text(note).font(.caption).foregroundStyle(.secondary).wrapping()
                }
            }
        } else {
            whoAndWhen
        }
    }

    /// The whole message, as written, for the pasteboard: a long press selects words, and this takes all of them. A reply held back has no words and no menu.
    @ViewBuilder
    private var copyButton: some View {
        if let words = entry.copyText { Button(Ja.Talk.copyMessage) { Pasteboard.copy(words) } }
    }

    /// Where a message stands: in the warning colour with a rule at its left when the node refused it or let it expire, or it was refused for good here.
    @ViewBuilder
    private func status(_ words: String) -> some View {
        if entry.hasProblem {
            Text(words).font(.subheadline).foregroundStyle(Theme.warning).wrapping().padding(.leading, 10)
                .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
        } else {
            Text(words).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    /// What the node refused or let expire a message for: the bold lead and one plain sentence in the warning colour with its rule, and the one next step beside it. The node's
    /// own sentence is never drawn, and a refusal the node made stays in the thread as it is: there is nothing to discard.
    private func refused(_ refusal: RefusalLine) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(Self.refusalWords(refusal)).font(.subheadline).foregroundStyle(Theme.warning).wrapping().padding(.leading, 10)
                .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
            switch refusal.refusal.nextStep {
            case .writeAgain?:
                Button(Ja.Talk.Refusal.writeAgain) { onWriteAgain?(refusal.messageID) }.buttonStyle(.bordered).font(.subheadline).disabled(isBusy)
            case .seeAgents? where onSeeAgents != nil:
                IconButton(name: .agent, word: Ja.Talk.Refusal.seeAgents) { onSeeAgents?() }
            case .howToFix? where onHowToFix != nil:
                Button(Ja.Talk.Refusal.howToFix) { onHowToFix?() }.buttonStyle(.bordered).font(.subheadline)
            case .howToFix?, .seeAgents?, nil:
                EmptyView()
            }
        }
    }

    /// The lead in bold and the sentence of the cause after it, as one text that wraps.
    private static func refusalWords(_ refusal: RefusalLine) -> AttributedString {
        var lead = AttributedString(Ja.Talk.Refusal.lead)
        lead.inlinePresentationIntent = .stronglyEmphasized
        return lead + AttributedString(refusal.sentence)
    }

    /// A reply held back is drawn by the app, never by the agent's words: a rule and a lock that a reply's text cannot make, whatever it says.
    private var held: some View {
        HStack(alignment: .top, spacing: 8) {
            Icon(.lock, size: 16).foregroundStyle(Theme.warning).padding(.top, 2)
            Text(Ja.Talk.held).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        .padding(.leading, 10)
        .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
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
            .padding(.top, 4)
            if pending.canDiscard {
                Text(Ja.Talk.Kept.discardExplain).font(.caption).foregroundStyle(.secondary).wrapping()
            }
        }
    }
}

/// The hairline under an entry: dashed under one that is kept on this device and not yet the node's.
struct EntryDivider: View {
    let isDashed: Bool

    var body: some View {
        Path { path in
            path.move(to: .zero)
            path.addLine(to: CGPoint(x: 10_000, y: 0))
        }
        .stroke(Theme.hairline, style: StrokeStyle(lineWidth: 1, dash: isDashed ? [4, 3] : []))
        .frame(height: 1)
        .clipped()
    }
}
#endif
