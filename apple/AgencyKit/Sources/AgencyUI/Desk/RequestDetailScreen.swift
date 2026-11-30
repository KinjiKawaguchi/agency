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

    @State private var boxBottom: CGFloat?
    @State private var showsSheet = false

    var body: some View {
        if layout.hasBoxColumn, let item = store.item(itemID) {
            columns(item)
        } else {
            oneColumn
        }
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
                    item: item, draft: store.draft(for: itemID), status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked,
                    onText: { store.setText($0, for: itemID) }, onPick: { store.toggleOption($0, for: itemID) },
                    onDecide: { decide(item) }, onComment: { comment() }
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
                    DecideBarView(bar: DecideBar(item: item, draft: store.draft(for: itemID))) { showsSheet = true }
                }
            }
            .sheet(isPresented: $showsSheet) { sheet }
        }
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
    }

    private func detail(_ item: DeskItem, showsAnswer: Bool, proxy: ScrollViewProxy) -> some View {
        RequestDetail(
            item: item, draft: store.draft(for: itemID), status: status, now: Date(), isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked,
            showsAnswer: showsAnswer,
            onText: { store.setText($0, for: itemID) },
            onPick: { store.toggleOption($0, for: itemID) },
            onDecide: { decide(item) },
            onComment: { comment() },
            onJumpToFirst: { withAnimation { proxy.scrollTo(RequestDetail.firstPostID, anchor: .top) } }
        )
        // Looking at a request is seeing its replies; one that comes while it is open is seen too.
        .task(id: item.replyCount) { store.seen.markSeen(item) }
    }

    /// The box to decide again, over the exchange, with a way to close it.
    @ViewBuilder
    private var sheet: some View {
        NavigationStack {
            ScrollView {
                if let item = store.item(itemID) {
                    DecideBox(
                        item: item, draft: store.draft(for: itemID), status: status, isDeviceReady: isDeviceReady, isDeviceChecked: isDeviceChecked,
                        onText: { store.setText($0, for: itemID) },
                        onPick: { store.toggleOption($0, for: itemID) },
                        onDecide: { decide(item) },
                        onComment: { comment() }
                    )
                    .padding(Theme.gutter)
                }
            }
            .navigationTitle(Ja.InboxItem.sheetTitle)
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(Ja.InboxItem.close) { showsSheet = false } }
            }
        }
        .presentationDetents([.large])
    }

    private var status: ReplyStatus {
        if store.sending.contains(itemID) { return .sending }
        if let failure = store.sendFailures[itemID] { return .failed(failure) }
        return .idle
    }

    private func decide(_ item: DeskItem) {
        guard let reply = store.draft(for: itemID).decision(for: item) else { return }
        Task { await send(reply) }
    }

    private func comment() {
        let text = store.draft(for: itemID).text
        Task { await send(.comment(text)) }
    }

    /// Decides, and moves on at once to the next item: the node is told from the outbox.
    private func send(_ reply: DeskReply) async {
        let pile = store.items
        await store.send(reply, for: itemID)
        if store.outbox.decidedItemIDs.contains(itemID) {
            showsSheet = false
            onMoveOn(Desk.next(after: itemID, in: pile))
        }
    }
}
#endif
