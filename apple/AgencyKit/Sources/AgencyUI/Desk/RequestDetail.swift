#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// Where a request's reply stands.
enum ReplyStatus: Equatable {
    case idle
    case sending
    case failed(String)
}

/// One request, open: its heading, the box to decide, and its posts, the newest first with the drafter's first explanation at the bottom. The content
/// only; `RequestDetailScreen` wires it to the store.
struct RequestDetail: View {
    let item: DeskItem
    let draft: DeskDraft
    let status: ReplyStatus
    let now: Date
    /// This phone's key is added, so a decision can be signed.
    var isDeviceReady = true
    /// Whether it is known if this phone's key is added: while the check runs, the screen does not say it is not.
    var isDeviceChecked = true
    /// Draws the note as plain text, for renderings that cannot draw an editable field.
    var isStatic = false
    /// Which older posts are shown from the start (a rendering shows them all).
    var startsExpanded = false
    let onText: @MainActor @Sendable (String) -> Void
    let onPick: (String) -> Void
    let onDecide: () -> Void
    let onComment: () -> Void
    /// Takes the screen to the first explanation.
    var onJumpToFirst: () -> Void = {}

    @State private var showsDocument = false
    @State private var isExpanded = false
    @Environment(\.keyProtection) private var protection

    /// The id of the first explanation, which the screen scrolls to.
    static let firstPostID = "first-post"

    private var request: Request { item.request }
    private var hasOptions: Bool { !request.options.isEmpty }
    private var controls: ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: status == .sending, isDeviceReady: isDeviceReady)
    }
    private var feed: PostFeed { PostFeed(item: item, isExpanded: isExpanded || startsExpanded) }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            header
            if !item.isMine {
                Text(item.deciderName.map(Ja.Inbox.othersWaiting) ?? Ja.Inbox.othersWaitingUnnamed)
                    .font(.subheadline).foregroundStyle(.secondary).wrapping().card()
            } else if !item.isAnswerableHere {
                Text(Ja.Paper.cannotAnswerHere).font(.subheadline).foregroundStyle(.secondary).wrapping().card()
            } else {
                answerBox
            }
            posts
        }
    }

    // MARK: Heading

    private var header: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                if let heading = InboxKindGroups.heading(of: item) { Tag(text: heading) }
                PlaceTag(text: Ja.Paper.team(org: item.org, team: item.team))
            }
            Text(request.title).font(.title2.bold()).multilineTextAlignment(.leading).wrapping()
            Text(Ja.InboxItem.from(item.drafterName, when: Ago.text(from: request.createdAt.date, now: now)))
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            if !item.blockedPeople.isEmpty {
                Text(Ja.InboxItem.blocked(item.blockedPeople.count)).font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            if let line = InboxCardWords.answerLine(of: item) {
                Text(line).font(.footnote.weight(.semibold)).wrapping()
            }
        }
    }

    // MARK: The box to decide

    private var answerBox: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if hasOptions {
                VStack(spacing: Theme.spacing) {
                    ForEach(request.options, id: \.key) { option in
                        OptionCard(option: option, isPicked: draft.optionKey == option.key, isEnabled: controls.canPick) { onPick(option.key) }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.InboxItem.options)
            }
            Text(hasOptions ? Ja.InboxItem.commentLabel(from: item.drafterName) : Ja.InboxItem.replyLabel)
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            note
            if !isDeviceReady && isDeviceChecked {
                Label(Ja.Device.heading, systemImage: "iphone.badge.exclamationmark").font(.footnote).foregroundStyle(Theme.warning).wrapping()
            }
            decideButton
            if controls.showsComment { commentButton }
            if hasOptions && request.kind != .question && draft.optionKey == nil {
                Text(Ja.InboxItem.needOption).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            statusLine
            Label(Ja.Key.confirmSend(protection), systemImage: Ja.Key.symbol(protection)).font(.caption).foregroundStyle(.secondary).wrapping()
        }
        .card()
    }

    @ViewBuilder
    private var note: some View {
        if isStatic {
            Text(draft.text.isEmpty ? " " : draft.text)
                .font(.body).wrapping().padding(Theme.spacing)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        } else {
            TextField("", text: Binding(get: { draft.text }, set: { onText($0) }), axis: .vertical)
                .lineLimit(3...10)
                .disabled(!controls.canPick)
                .padding(Theme.spacing)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
                .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline))
        }
    }

    private var decideButton: some View {
        Button(action: onDecide) {
            Text(controls.decideLabel).font(.headline).multilineTextAlignment(.center).lineLimit(6).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        .controlSize(.large)
        .disabled(!controls.canDecide)
    }

    private var commentButton: some View {
        Button(action: onComment) {
            Text(Ja.InboxItem.comment).font(.headline).multilineTextAlignment(.center).lineLimit(3).wrapping().frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .controlSize(.large)
        .disabled(!controls.canComment)
    }

    @ViewBuilder
    private var statusLine: some View {
        switch status {
        case .idle:
            EmptyView()
        case .sending:
            HStack(spacing: 8) { ProgressView(); Text(Ja.Paper.sending).font(.footnote) }
        case .failed(let reason):
            Label(Ja.Paper.sendFailed(reason), systemImage: "exclamationmark.triangle.fill")
                .font(.footnote).foregroundStyle(Theme.danger).wrapping()
        }
    }

    // MARK: The posts

    private var posts: some View {
        let feed = feed
        return VStack(alignment: .leading, spacing: 10) {
            if feed.hasJump {
                Button(Ja.InboxItem.jumpToFirst, action: onJumpToFirst).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(maxWidth: .infinity)
            }
            ForEach(feed.shown) { post($0) }
            if feed.hiddenCount > 0 {
                Button(Ja.InboxItem.showOlder(feed.hiddenCount)) { isExpanded = true }.buttonStyle(.bordered).frame(maxWidth: .infinity)
            } else if feed.canFold {
                Button(Ja.InboxItem.foldOlder) { isExpanded = false }.buttonStyle(.bordered).frame(maxWidth: .infinity)
            }
            firstPost(feed.first)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.InboxItem.threadLabel)
    }

    private func who(_ name: String, at: Instant) -> some View {
        HStack(spacing: 8) {
            Text(name).font(.footnote.weight(.bold))
            Text(Ago.text(from: at.date, now: now)).font(.footnote).foregroundStyle(.secondary)
            Spacer(minLength: 0)
        }
    }

    /// A message after the first explanation: the same shape for the owner's and for the one who drafted it; the owner's is tinted.
    private func post(_ post: Post) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            who(post.who, at: post.at)
            if let choice = post.choice { Text(Ja.InboxItem.chose(choice)).font(.body).wrapping() }
            if !post.text.isEmpty { Text(post.text).font(.body).wrapping() }
        }
        .padding(Theme.spacing)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(post.isFromViewer ? Color.accentColor.opacity(0.12) : Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        .accessibilityElement(children: .combine)
    }

    /// The drafter's first explanation: what the request is about, and the document when it has one.
    private func firstPost(_ post: Post) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            who(post.who, at: post.at)
            if !post.text.isEmpty { Text(post.text).font(.body).wrapping() }
            if let document = request.document, !document.isEmpty { documentSection(document) }
        }
        .card()
        .id(Self.firstPostID)
    }

    private func documentSection(_ document: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Button {
                showsDocument.toggle()
            } label: {
                HStack {
                    Text(Ja.Paper.readDocument(characters: document.unicodeScalars.count)).font(.subheadline.weight(.semibold))
                    Spacer(minLength: 0)
                    Image(systemName: showsDocument || isStatic ? "chevron.up" : "chevron.down")
                }
            }
            .buttonStyle(.plain)
            if showsDocument || isStatic { SafeMarkdownView(document: document) }
        }
    }
}
#endif
