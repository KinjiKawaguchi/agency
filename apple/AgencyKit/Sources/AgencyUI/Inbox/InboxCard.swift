#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The small label of where a request comes from: the org and the team.
struct PlaceTag: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.caption)
            .foregroundStyle(.secondary)
            .padding(.horizontal, 8)
            .padding(.vertical, 1)
            .overlay(Theme.controlCorner.stroke(Theme.hairline))
            .lineLimit(1)
    }
}

/// One request of the inbox: where it comes from and when it last moved, its title, and who is waiting for it.
struct InboxCard: View {
    let item: DeskItem
    let now: Date
    /// The words searched for: marked where they stand, and, when only a post holds them, that post's part around them.
    var words = ""
    /// How many replies the owner has not seen.
    var unreadReplies = 0
    /// The request is the one that is open beside the list.
    var isSelected = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: Ja.Paper.team(org: item.org, team: item.team))
                Spacer(minLength: 0)
                Text(Ago.text(from: InboxCardWords.lastMoved(item).date, now: now)).font(.caption).foregroundStyle(.secondary)
            }
            title
                .font(.headline)
                .multilineTextAlignment(.leading)
                .lineLimit(4)
                .wrapping()
            if let hit = InboxHit(of: item, words: words) {
                Text(InboxHighlight.text(Ja.Inbox.hit(who: hit.who, excerpt: hit.excerpt), words: words))
                    .font(.footnote).lineLimit(3).padding(.horizontal, 8).padding(.vertical, 4).wrapping()
                    .background(Theme.hairline.opacity(0.5), in: RoundedRectangle(cornerRadius: Theme.panelCorner))
            }
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                if item.ruleRequest != nil { Tag(text: Ja.RuleRequest.mark, color: Theme.warning) }
                Text(line)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .lineLimit(3)
                    .wrapping()
            }
            // Whom it is answered for has a line of its own, whole: the label is the owner's own text and may be long.
            if let line = InboxCardWords.answerLine(of: item) { Text(line).font(.footnote.weight(.semibold)).wrapping() }
        }
        .card(selected: isSelected)
        .overlay(alignment: .leading) { if item.ruleRequest != nil { Theme.warning.frame(width: Theme.ruleWidth) } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityValue(unreadReplies > 0 ? Ja.Inbox.newReplyMark : "")
    }

    /// The title, with a dot before it while there is a reply the owner has not seen.
    private var title: Text {
        let heading = Text(InboxHighlight.text(item.title, words: words))
        guard unreadReplies > 0 else { return heading }
        return Text(Image(systemName: "circle.fill")).font(.system(size: 9)).foregroundStyle(Color.accentColor) + Text("  ") + heading
    }

    /// Who drafted it and who waits, how many posts it holds, and how many replies are new.
    private var line: AttributedString {
        var result = InboxHighlight.text(InboxCardWords.line(of: item), words: words)
        if item.isMine, item.postCount > 1 { result += AttributedString(" · " + Ja.Inbox.posts(item.postCount)) }
        if unreadReplies > 0 {
            var new = AttributedString(" · " + Ja.Inbox.newReplies(unreadReplies))
            new.foregroundColor = .accentColor
            new.font = .footnote.bold()
            result += new
        }
        return result
    }

}

/// A change that waits for the root key, as short as a row: from which org and when, the start of what it changes, and, where this device may approve it, the button that
/// opens the approval. A press on the row opens all of it, with the command that signs it.
struct SignatureCard: View {
    let item: RootChangeNotice.Item
    let now: Date
    var words = ""
    /// Opens the approval of the change; `nil` where this device does not approve it.
    var onApprove: (() -> Void)?
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Button { isOpen = true } label: { facts.frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle()) }
                .buttonStyle(.plain)
            if let onApprove {
                Text(Ja.HeldApproval.offer).font(.footnote).foregroundStyle(.secondary).wrapping()
                Button(action: onApprove) { Text(Ja.HeldApproval.approve) }
                    .buttonStyle(.bordered)
                    .accessibilityHint(item.what)
            }
        }
        .card()
        .sheet(isPresented: $isOpen) { RootChangeSheet(item: item, now: now) { isOpen = false } }
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: item.org)
                Spacer(minLength: 0)
                if let at = item.receivedAt { Text(Ago.text(from: at, now: now)).font(.caption).foregroundStyle(.secondary) }
            }
            Text(Ja.Inbox.orgChange).font(.headline).multilineTextAlignment(.leading).wrapping()
            Text(InboxHighlight.text(item.what, words: words)).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.leading).lineLimit(2).wrapping()
            Text(Ja.Inbox.signAt).font(.footnote).foregroundStyle(.secondary).wrapping()
        }
    }
}
#endif
