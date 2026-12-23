#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A request open, wired to the store: the draft lives there, and so does the sending. While its box to decide is scrolled out of sight a bar at the
/// bottom opens a sheet that holds the box again, so that a long exchange never hides the way to decide.
struct RequestDetailScreen: View {
    let store: DeskStore
    let isDeviceReady: Bool
    let isDeviceChecked: Bool
    let itemID: String
    /// How the inbox is laid out: in the widest layout the box to decide has a column of its own, and the bar is not needed.
    var layout: InboxLayout = .phone
    /// Called once a decision of this item is kept: the next item to open, or `nil` to go back to the pile.
    let onMoveOn: (String?) -> Void
    /// Speaking into the note: made once for the request, so that listening goes on while the box is drawn again; `nil` where the app has no voice.
    @State private var voice: VoiceInputStore?

    init(
        store: DeskStore, isDeviceReady: Bool, isDeviceChecked: Bool, itemID: String, layout: InboxLayout = .phone, voice: VoiceKit? = nil,
        onMoveOn: @escaping (String?) -> Void
    ) {
        self.store = store
        self.isDeviceReady = isDeviceReady
        self.isDeviceChecked = isDeviceChecked
        self.itemID = itemID
        self.layout = layout
        self.onMoveOn = onMoveOn
        _voice = State(initialValue: voice.map { VoiceInputStore.forNote(of: itemID, in: store, kit: $0) })
    }

    @State private var boxBottom: CGFloat?
    /// The sheet that is up: the box to decide the bar opened, or the confirmation of what is about to be sent.
    @State private var sheet: ActiveSheet?
    @Environment(\.accessibilityReduceMotion) private var reducesMotion
    /// The confirmation that is up over the box sheet, when the decision was made from the box in it: cancelling it shows the box again.
    @State private var confirmationOverBox: PendingConfirmation?
    /// The owner ticked "次回から、この確認を表示しない" on the confirmation that is up.
    @State private var skipsNext = false
    /// The explanation the owner was shown when the request was opened, or when they last said they had read a new one; `nil` until the request has been read.
    @State private var watch: ExplanationWatch?
    /// The menu of Decide over a request's page is open.
    @State private var isPageMenuOpen = false

    /// The explanation is not the one the owner was shown: what sends waits, and the change is said.
    private var isHeld: Bool {
        guard let watch, let item = store.item(itemID) else { return false }
        return watch.isHeld(now: store.explanation(of: item))
    }

    private struct PendingConfirmation: Identifiable {
        let reply: DeskReply
        var id: String { "confirm" }
    }

    private enum ActiveSheet: Identifiable {
        case box
        case confirm(DeskReply)

        var id: String {
            switch self {
            case .box: "box"
            case .confirm: "confirm"
            }
        }
    }

    var body: some View {
        Group {
            if let item = store.item(itemID), let rule = item.ruleRequest {
                ScrollView { RuleRequestDetail(item: item, rule: rule).padding(Theme.gutter) }
            } else if let item = store.item(itemID), let page = pageToShow(in: item) {
                pageScreen(item, page: page)
            } else if layout.hasBoxColumn, let item = store.item(itemID) {
                columns(item)
            } else {
                oneColumn
            }
        }
        // The explanation the owner is shown at this moment is the one decisions are made on, until the runtime replaces it, whichever way the request is laid out.
        // When the node says it lists `richRequests` the explanation appears, which is not a replacement: the baseline is taken again then.
        .task(id: "\(itemID)|\(store.listsRichRequests)|\(store.item(itemID) != nil)") {
            guard let item = store.item(itemID) else { return }
            watch = ExplanationWatch(seeing: store.explanation(of: item))
        }
        .environment(\.noteVoice, voice)
        // A send that failed is felt once, whichever box says it.
        .haptic(trigger: failure) { HapticMoment.failureAppeared(from: $0, to: $1) }
    }

    // MARK: The widest layout: the request, and the box to decide in a column of its own

    private func columns(_ item: DeskItem) -> some View {
        InboxDetailColumns {
            ScrollViewReader { proxy in
                ScrollView {
                    detail(item, showsAnswer: false, proxy: proxy).padding(Theme.gutter)
                }
            }
        } box: {
            ScrollView {
                AnswerSlot(
                    item: item, draft: store.draft(for: itemID), status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isHeld: isHeld,
                    onText: { store.setText($0, for: itemID) }, onPick: { store.toggleOption($0, for: itemID) },
                    onDecide: { decide(item) }, onComment: { comment() }, onPlace: { store.setPlace($0, for: itemID) }
                )
                .padding(Theme.gutter)
            }
        }
    }

    // MARK: One column (a phone, and a list beside the request): the box above the posts, and the bar when it is out of sight

    private var oneColumn: some View {
        ScrollViewReader { proxy in
            ScrollView {
                if let item = store.item(itemID) {
                    detail(item, showsAnswer: true, proxy: proxy).padding(Theme.gutter)
                } else if store.hasAnswer {
                    Text(Ja.Desk.nothingToDecide).font(.body).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
                } else {
                    // Opened from a notification before the desk was read: the request is not missing, it is not read yet.
                    SkeletonCard().padding(Theme.gutter)
                }
            }
            .coordinateSpace(name: RequestDetail.scrollSpace)
            .onPreferenceChange(DecideBoxBottomKey.self) { boxBottom = $0 }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if let item = store.item(itemID), DecideBar.isShown(item: item, boxBottom: boxBottom) {
                    DecideBarView(bar: DecideBar(item: item, draft: store.draft(for: itemID)), failure: failure, isHeld: isHeld) { sheet = .box }
                }
            }
            .environment(\.isBehindSheet, sheet != nil)
            .sheet(item: $sheet) { sheetContent($0) }
            // The box in the sheet is closed when the explanation is replaced under it, so that the notice, which is behind it, is seen.
            .onChange(of: isHeld) { _, held in if held { sheet = nil } }
        }
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
    }

    private func detail(_ item: DeskItem, showsAnswer: Bool, isThreadOnly: Bool = false, proxy: ScrollViewProxy?) -> some View {
        RequestDetail(
            item: item, draft: store.draft(for: itemID), status: status, now: Date(), isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked,
            isExplanationChanged: isHeld, showsExplanation: store.listsRichRequests, onReadExplanation: { watch?.acknowledge(now: store.explanation(of: item)) }, layout: layout, showsAnswer: showsAnswer, isThreadOnly: isThreadOnly, pendingComments: store.pendingComments(for: itemID),
            onText: { store.setText($0, for: itemID) },
            onPick: { store.toggleOption($0, for: itemID) },
            onDecide: { decide(item) },
            onComment: { comment() },
            onJumpToFirst: { withAnimation(Motion.scroll(reducesMotion: reducesMotion)) { proxy?.scrollTo(RequestDetail.firstPostID, anchor: .top) } },
            onPlace: { store.setPlace($0, for: itemID) }
        )
        // Looking at a request is seeing its replies; one that comes while it is open is seen too.
        .task(id: item.replyCount) { store.seen.markSeen(item) }
    }

    // MARK: A request with a page: the page is the main pane, the box is in a menu, the thread is in a drawer

    /// The page of the request when this app draws it: the node lists `richRequests`, and the app can run a page (WebKit).
    private func pageToShow(in item: DeskItem) -> Explanation.Page? {
        #if canImport(WebKit) && canImport(Network)
        return store.listsRichRequests ? item.request.explanation?.page : nil
        #else
        return nil
        #endif
    }

    #if canImport(WebKit) && canImport(Network)
    private func pageScreen(_ item: DeskItem, page: Explanation.Page) -> some View {
        let feed = PostFeed(item: item, isExpanded: true)
        let report = PageReport()
        let groups = report.commentsByPlace(Array(feed.all.reversed()))
        return PageRequestScreen(
            title: item.request.title, author: item.drafterName, page: page, isQuestion: item.request.kind == .question, layout: layout,
            threadCount: feed.all.count, commentCount: groups.reduce(0) { $0 + $1.comments.count }, isHeld: isHeld,
            onReadExplanation: { watch?.acknowledge(now: store.explanation(of: item)) }, isMenuOpen: $isPageMenuOpen,
            menu: {
                AnswerSlot(
                    item: item, draft: store.draft(for: itemID), status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isHeld: isHeld,
                    onText: { store.setText($0, for: itemID) }, onPick: { store.toggleOption($0, for: itemID) },
                    onDecide: { isPageMenuOpen = false; decide(item) }, onComment: { isPageMenuOpen = false; comment() },
                    pageReport: report, onPlace: { store.setPlace($0, for: itemID) }, choosesFirst: true
                )
            },
            thread: { detail(item, showsAnswer: false, isThreadOnly: true, proxy: nil) },
            comments: { PlaceCommentsView(groups: groups, now: Date(), saysWhenNone: true) },
            composer: {
                if PageCommentComposer.isAvailable(for: item) {
                    Divider()
                    PageCommentComposer(
                        item: item, draft: store.draft(for: itemID), isDeviceReady: isDeviceReady, isHeld: isHeld, pageReport: report,
                        onText: { store.setText($0, for: itemID) }, onPlace: { store.setPlace($0, for: itemID) }, onComment: { comment() }
                    )
                }
            }
        )
        .environment(\.isBehindSheet, sheet != nil)
        .sheet(item: $sheet) { sheetContent($0) }
        // A replaced explanation closes the menu too, so that the notice above the page is seen.
        .onChange(of: isHeld) { _, held in if held { isPageMenuOpen = false; sheet = nil } }
    }
    #endif

    /// The sheet that is up: the box to decide again, over the exchange, or the confirmation.
    @ViewBuilder
    private func sheetContent(_ active: ActiveSheet) -> some View {
        switch active {
        case .box: boxSheet
        case .confirm(let reply): confirmSheet(reply) { sheet = nil }
        }
    }

    private var boxSheet: some View {
        // The sheet is the box in front: it inherits the page's environment, which says a sheet is up, and puts that right here.
        NavigationStack {
            ScrollView {
                if let item = store.item(itemID) {
                    DecideBox(
                        item: item, draft: store.draft(for: itemID), status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked, isHeld: isHeld,
                        onText: { store.setText($0, for: itemID) },
                        onPick: { store.toggleOption($0, for: itemID) },
                        onDecide: { decide(item) },
                        onComment: { comment() },
                        onPlace: { store.setPlace($0, for: itemID) }
                    )
                    .padding(Theme.gutter)
                }
            }
            .environment(\.isBehindSheet, false)
            .navigationTitle(Ja.InboxItem.sheetTitle)
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Ja.InboxItem.close) { sheet = nil } }
            }
        }
        // A decision made from the box in this sheet is confirmed over it, so that cancelling shows the box the owner came from.
        .sheet(item: $confirmationOverBox) { pending in confirmSheet(pending.reply) { confirmationOverBox = nil } }
        .presentationDetents([.large])
        .roundSheet()
    }

    @ViewBuilder
    private func confirmSheet(_ reply: DeskReply, onCancel: @escaping () -> Void) -> some View {
        if let item = store.item(itemID) {
            ConfirmSheet(
                summary: ConfirmationSummary(item: item, reply: reply), skipsNext: $skipsNext,
                onSend: {
                    // An explanation that was replaced while the confirmation was up is not signed on: the sheet closes and the notice is what is left.
                    guard !isHeld else { sheet = nil; confirmationOverBox = nil; return }
                    // The checkbox and the setting are one value: ticking it here turns the confirmation off, and the setting turns it back on.
                    if skipsNext { store.confirmation.set(isRequired: false) }
                    sheet = nil
                    confirmationOverBox = nil
                    Task { await send(reply) }
                },
                onCancel: onCancel
            )
            .presentationDetents([.medium, .large])
            .roundSheet()
        }
    }

    /// Why the last send failed, for the bar: the box that draws it can be scrolled out of sight.
    private var failure: String? {
        if case .failed(let reason) = status { return reason }
        return nil
    }

    private var status: ReplyStatus {
        if store.sending.contains(itemID) { return .sending }
        if let failure = store.sendFailures[itemID] { return .failed(failure) }
        return .idle
    }

    private func decide(_ item: DeskItem) {
        guard let reply = store.draft(for: itemID).decision(for: item) else { return }
        submit(reply)
    }

    private func comment() {
        submit(.comment(store.draft(for: itemID).sentText))
    }

    /// The owner is asked to confirm what is about to be sent, unless they turned the confirmation off; then it is signed and sent at once.
    private func submit(_ reply: DeskReply) {
        // What is heard after this press is not in what is signed.
        voice?.stopForSending()
        // Nothing is signed on an explanation the owner has not been shown.
        guard !isHeld else { return }
        // The first decision after the owner has read a replaced explanation is confirmed, whatever the setting says.
        if store.confirmation.isRequired || watch?.isConfirmationForced == true {
            watch?.confirmationShown()
            skipsNext = false
            if case .box = sheet { confirmationOverBox = PendingConfirmation(reply: reply) } else { sheet = .confirm(reply) }
        } else {
            Task { await send(reply) }
        }
    }

    /// Decides, and moves on at once to the next item: the node is told from the outbox.
    private func send(_ reply: DeskReply) async {
        // Nothing is signed on an explanation the owner has not been shown, whichever way the signing was reached.
        guard !isHeld else { return }
        let pile = store.items
        await store.send(reply, for: itemID)
        if store.outbox.decidedItemIDs.contains(itemID) {
            sheet = nil
            onMoveOn(Desk.next(after: itemID, in: pile))
        }
    }
}
#endif
