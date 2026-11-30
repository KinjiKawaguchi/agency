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

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: Ja.Paper.team(org: item.org, team: item.team))
                Spacer(minLength: 0)
                Text(Ago.text(from: InboxCardWords.lastMoved(item).date, now: now)).font(.caption).foregroundStyle(.secondary)
            }
            Text(item.request.title)
                .font(.headline)
                .multilineTextAlignment(.leading)
                .lineLimit(4)
                .wrapping()
            Text(InboxCardWords.line(of: item))
                .font(.footnote)
                .foregroundStyle(.secondary)
                .lineLimit(3)
                .wrapping()
            // Whom it is answered for has a line of its own, whole: the label is the owner's own text and may be long.
            if let line = InboxCardWords.answerLine(of: item) { Text(line).font(.footnote.weight(.semibold)).wrapping() }
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}

/// A change that waits for the root key: what it changes, from which org and when, and where it is signed.
struct SignatureCard: View {
    let item: RootChangeNotice.Item
    let now: Date

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                PlaceTag(text: item.org)
                Spacer(minLength: 0)
                if let at = item.receivedAt { Text(Ago.text(from: at, now: now)).font(.caption).foregroundStyle(.secondary) }
            }
            Text(item.what).font(.headline).multilineTextAlignment(.leading).lineLimit(4).wrapping()
            Text(Ja.Inbox.signAt).font(.footnote).foregroundStyle(.secondary).wrapping()
            Text(RootChangeNotice.command).font(.footnote.monospaced()).textSelection(.enabled).wrapping()
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}
#endif
