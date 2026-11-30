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
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.hairline))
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

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: Ja.Paper.team(org: item.org, team: item.team))
                Spacer(minLength: 0)
                Text(Ago.text(from: Self.lastMoved(item).date, now: now)).font(.caption).foregroundStyle(.secondary)
            }
            title
                .font(.headline)
                .multilineTextAlignment(.leading)
                .lineLimit(4)
                .wrapping()
            if let hit = InboxHit(of: item, words: words) {
                Text(InboxHighlight.text(Ja.Inbox.hit(who: hit.who, excerpt: hit.excerpt), words: words))
                    .font(.footnote).lineLimit(3).padding(.horizontal, 8).padding(.vertical, 4).wrapping()
                    .background(Theme.hairline.opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
            }
            Text(line)
                .font(.footnote)
                .foregroundStyle(.secondary)
                .lineLimit(3)
                .wrapping()
            // Whom it is answered for has a line of its own, whole: the label is the owner's own text and may be long.
            if let answered = item.answersFor {
                Text(Ja.Desk.answerFor(answered)).font(.footnote.weight(.semibold)).wrapping()
            }
        }
        .card()
        .accessibilityElement(children: .combine)
    }

    /// The title, with a dot before it while there is a reply the owner has not seen.
    private var title: Text {
        let words = Text(InboxHighlight.text(item.request.title, words: words))
        guard unreadReplies > 0 else { return words }
        return Text(Image(systemName: "circle.fill")).font(.system(size: 9)).foregroundStyle(Color.accentColor) + Text("  ") + words
    }

    /// Who drafted it and who waits, how many posts it holds, and how many replies are new.
    private var line: AttributedString {
        var result = InboxHighlight.text(Self.line(of: item), words: words)
        if item.isMine, item.postCount > 1 { result += AttributedString(" · " + Ja.Inbox.posts(item.postCount)) }
        if unreadReplies > 0 {
            var new = AttributedString(" · " + Ja.Inbox.newReplies(unreadReplies))
            new.foregroundColor = .accentColor
            new.font = .footnote.bold()
            result += new
        }
        return result
    }

    /// The last thing that happened to it: the newest message of its thread, else when it was made.
    static func lastMoved(_ item: DeskItem) -> Instant {
        item.request.thread?.last?.at ?? item.request.createdAt
    }

    /// Who drafted it, and how many members cannot go on until it is decided; for someone else's, whose it is.
    static func line(of item: DeskItem) -> String {
        guard item.isMine else { return Ja.Inbox.othersWaiting(item.deciderName ?? "—") }
        var parts = [Ja.Inbox.from(item.drafterName)]
        if !item.blockedPeople.isEmpty { parts.append(Ja.Inbox.membersWaiting(item.blockedPeople.count)) }
        return parts.joined(separator: " · ")
    }
}

/// A change that waits for the root key: what it changes, from which org and when, and where it is signed.
struct SignatureCard: View {
    let item: RootChangeNotice.Item
    let now: Date
    var words = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: item.org)
                Spacer(minLength: 0)
                if let at = item.receivedAt { Text(Ago.text(from: at, now: now)).font(.caption).foregroundStyle(.secondary) }
            }
            Text(InboxHighlight.text(item.what, words: words)).font(.headline).multilineTextAlignment(.leading).lineLimit(4).wrapping()
            Text(Ja.Inbox.signAt).font(.footnote).foregroundStyle(.secondary).wrapping()
            Text(RootChangeNotice.command).font(.footnote.monospaced()).textSelection(.enabled).wrapping()
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}
#endif
