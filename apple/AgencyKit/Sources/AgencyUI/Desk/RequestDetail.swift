#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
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
    /// The explanation is not the one the owner was shown (the runtime replaced it while the request was open): it says so above the box, and what sends waits until
    /// the owner has read it.
    var isExplanationChanged = false
    /// Whether the home node lists `richRequests`: an explanation is drawn only then, and `context` otherwise.
    var showsExplanation = true
    var onReadExplanation: () -> Void = {}
    /// How the inbox is laid out: in a wide layout the parts of an explanation stand two to a row.
    var layout: InboxLayout = .phone
    /// The box to decide is drawn here, above the posts; in the widest layout it has a column of its own and is left out.
    var showsAnswer = true
    /// Which older posts are shown from the start (a rendering shows them all).
    var startsExpanded = false
    /// The owner's comments the node has not taken yet: the thread shows them at once, as the owner's own posts.
    var pendingComments: [PendingDecision] = []
    let onText: @MainActor @Sendable (String) -> Void
    let onPick: (String) -> Void
    let onDecide: () -> Void
    let onComment: () -> Void
    /// Takes the screen to the first explanation.
    var onJumpToFirst: () -> Void = {}
    /// What the drawn page told of itself, and where the owner's choice of one of its places goes.
    var pageReport = PageReport()
    var onPlace: (PagePlace?) -> Void = { _ in }

    @State private var showsDocument = false
    @State private var isExpanded = false

    /// The id of the first explanation, which the screen scrolls to.
    static let firstPostID = "first-post"
    /// The name of the scrolling space the screen gives, in which the box to decide tells where it is.
    static let scrollSpace = "request-detail"

    private var request: Request { item.request }
    private var feed: PostFeed { PostFeed(item: item, isExpanded: isExpanded || startsExpanded, pending: pendingComments) }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            header
            if isExplanationChanged { ExplanationChangedNotice(onRead: onReadExplanation) }
            if showsAnswer {
                AnswerSlot(
                    item: item, draft: draft, status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isStatic: isStatic, isHeld: isExplanationChanged,
                    onText: onText, onPick: onPick, onDecide: onDecide, onComment: onComment, pageReport: pageReport, onPlace: onPlace
                )
                .background(GeometryReader { box in Color.clear.preference(key: DecideBoxBottomKey.self, value: box.frame(in: .named(Self.scrollSpace)).maxY) })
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
            AuthoredText(text: request.title).font(.title2.bold()).multilineTextAlignment(.leading).wrapping()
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
            placeComments(pageReport.commentsByPlace(Array(feed.all.reversed())))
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

    /// A message after the first explanation: the same shape for the owner's and for the one who drafted it, a post told from the next by a hairline; the owner's has a rule in the margin at its left.
    private func post(_ post: Post) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            who(post.who, at: post.at)
            if let choice = post.choice { Text(Ja.InboxItem.chose(choice)).font(.body).wrapping() }
            if let place = post.place {
                Text(Ja.InboxItem.aboutPlace(NodeLabel.shown(pageReport.shown(place).heading))).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            if !post.text.isEmpty { AuthoredText(text: post.text).font(.body).wrapping() }
        }
        .card()
        .ownRule(post.isFromViewer)
        .accessibilityElement(children: .combine)
    }

    /// The drafter's first explanation: what the request is about, and the document when it has one.
    private func firstPost(_ post: Post) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            who(post.who, at: post.at)
            // What the author wrote in parts, when the node served it; otherwise `context`, which says the same as text.
            if showsExplanation, let explanation = request.explanation {
                ExplanationView(explanation: explanation, author: post.who, columns: layout.isSplit ? 2 : 1)
            } else if !post.text.isEmpty {
                AuthoredText(text: post.text).font(.body).wrapping()
            }
            if showsExplanation, let page = request.explanation?.page { pageBlock(page, author: post.who) }
            if let document = request.document, !document.isEmpty { documentSection(document) }
        }
        .card()
        .id(Self.firstPostID)
    }

    /// The author's page, when the explanation has one and the app can run pages (the Apple platforms with WebKit); the words of the explanation stand as they are above it.
    @ViewBuilder
    private func pageBlock(_ page: Explanation.Page, author: String) -> some View {
        #if canImport(WebKit) && canImport(Network)
        PageBlock(author: author, page: page)
        #endif
    }

    /// The comments on the page's places, by place: each place's heading (marked when the page as it is now does not have it), then its comments, oldest first. Shown once a post names a place.
    @ViewBuilder
    private func placeComments(_ groups: [PlaceComments]) -> some View {
        if !groups.isEmpty {
            VStack(alignment: .leading, spacing: 10) {
                Text(Ja.InboxItem.placeComments).font(.headline).accessibilityAddTraits(.isHeader)
                ForEach(groups) { group in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(NodeLabel.shown(group.place.heading)).font(.subheadline.weight(.semibold)).wrapping()
                        if !group.isInPage { Text(Ja.InboxItem.placeNotInPage).font(.caption).foregroundStyle(.secondary).wrapping() }
                        ForEach(group.comments) { comment in
                            VStack(alignment: .leading, spacing: 2) {
                                who(comment.who, at: comment.at)
                                AuthoredText(text: comment.text).font(.body).wrapping()
                            }
                        }
                    }
                }
            }
            .card()
            .accessibilityElement(children: .contain)
        }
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
