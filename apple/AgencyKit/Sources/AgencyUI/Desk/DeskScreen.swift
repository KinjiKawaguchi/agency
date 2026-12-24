#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The desk tab: the pile, a request open, and the banners that say what is wrong.
public struct DeskScreen: View {
    private let store: DeskStore
    private let pairing: PairingStore?
    /// Approves the changes that wait for the root key from this device; `nil` when it has no key.
    private let approvals: HeldApprovalStore?
    private let notice: String?
    private let onSignInAgain: () -> Void
    /// What the box to decide needs to take its note by voice; `nil` offers no mic.
    private let voice: VoiceKit?
    @Binding private var openItemID: String?
    /// The request that is open: one value for every width. One column pushes it over the list, a wider layout draws it beside the list, and a change of
    /// width (rotation, Split View) carries it from one to the other.
    @State private var open = InboxSelection()
    /// How many decisions were kept since this screen came up: the screen outlives the request that was decided, so the haptic of a kept decision is its.
    @State private var decisionsKept = 0
    @State private var inbox = InboxController()
    @State private var typing = TypingState()
    @Environment(\.horizontalSizeClass) private var sizeClass

    /// - Parameters:
    ///   - pairing: whether this phone is added, and how to get it added; `nil` when this phone has no key.
    ///   - approvals: approving a change that waits for the root key from this device; `nil` when it has no key.
    ///   - notice: something the app has to say above the desk, such as why there is no key.
    ///   - openItemID: a request to open (from a notification); the screen opens it and sets this back to `nil`.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        store: DeskStore, pairing: PairingStore?, approvals: HeldApprovalStore? = nil, notice: String? = nil, openItemID: Binding<String?>,
        voice: VoiceKit? = nil, onSignInAgain: @escaping () -> Void
    ) {
        self.voice = voice
        self.store = store
        self.pairing = pairing
        self.approvals = approvals
        self.notice = notice
        _openItemID = openItemID
        self.onSignInAgain = onSignInAgain
    }

    public var body: some View {
        GeometryReader { geometry in
            let layout = InboxLayout(width: geometry.size.width, isCompact: sizeClass == .compact)
            NavigationStack(path: Binding(get: { open.stack(in: layout) }, set: { open.follow(stack: $0, in: layout) })) {
                Group {
                    if layout.isSplit { split(layout) } else { phone }
                }
                // The entry already says where the person is: on an iPhone and an iPad the list has no title bar over it and starts with its filter band; a request opened over it has its own.
                // The title is set on every platform: where the bar is hidden it is not drawn, and the way back of a request opened over the list takes its words from it.
                #if os(iOS)
                .toolbar(.hidden, for: .navigationBar)
                #endif
                .navigationTitle(Ja.Inbox.title)
                .navigationDestination(for: String.self) { id in
                    Group {
                        if let decisionID = DecidedKey.decisionID(in: id) {
                            DecidedRequestScreen(store: store, decisionID: decisionID)
                        } else {
                            RequestDetailScreen(
                                store: store, isDeviceReady: pairing?.isReady ?? false, isDeviceChecked: pairing.map(\.hasAnswer) ?? true,
                                itemID: id, voice: voice, onMoveOn: { moveOn(to: $0, in: layout) }
                            )
                        }
                    }
                    #if os(iOS)
                    .toolbar(.visible, for: .navigationBar)
                    #endif
                }
            }
        }
        .environment(\.typing, typing)
        .background { keys }
        .heldApprovalSheet(approvals)
        .haptic(trigger: decisionsKept) { _, _ in .success }
        .haptic(trigger: pairing?.status) { HapticMoment.phoneAdded(from: $0, to: $1) }
        .onChange(of: openItemID, initial: true) { _, id in
            guard let id else { return }
            open.name(id, among: store.items)
            openItemID = nil
        }
        // A request a notification names may be newer than what the desk last read: the desk is read again, when that is not already under way.
        .onChange(of: openItemID) { _, id in
            if id != nil, open.isAbsent(from: store.items), store.hasReadEnded { Task { await reload() } }
        }
        // What is open is dropped when the request leaves the inbox (decided, or no longer the owner's), or when a read has ended without it.
        .onChange(of: store.items) { keepOpen() }
        .onChange(of: open.itemID) { _, id in if id != nil { withAnimation { pairing?.noteAddedSeen() } } }
        .onChange(of: store.readEnd) { keepOpen() }
        .task {
            await pairing?.refresh()
            await store.refresh()
        }
        // A phone waiting to be approved, or whose state could not be read, asks again by itself, so the card goes away when it is.
        .task(id: needsAnotherRead) {
            while needsAnotherRead, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(4))
                await pairing?.refresh()
            }
        }
    }

    /// The keys for a hardware keyboard that act on the list and the open request (the options' keys are on the options): j and k move along the list as it is drawn, Escape closes
    /// the request that is open. They stand outside the stack, so that they are there over a request pushed on a phone too, and none is bound while a text field has the focus.
    @ViewBuilder
    private var keys: some View {
        if !typing.isTyping {
            ZStack {
                Button(Ja.InboxItem.nextRequest) { step(1) }.keyboardShortcut("j", modifiers: [])
                Button(Ja.InboxItem.previousRequest) { step(-1) }.keyboardShortcut("k", modifiers: [])
                if open.itemID != nil {
                    Button(Ja.InboxItem.closeRequest) { open.select(nil, among: store.items) }.keyboardShortcut(.escape, modifiers: [])
                }
            }
            .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
        }
    }

    private func step(_ direction: Int) {
        let list = InboxList(items: store.items, filter: inbox.filter, query: inbox.query)
        let ids = list.shownItemIDs(folds: inbox.folds)
        if let id = DeskKeys.neighbour(of: open.itemID, step: direction, in: ids) { open.select(id, among: store.items) }
    }

    /// A decision of the open item is kept: the next item opens at once, or the pile shows when no other waits for the owner.
    private func moveOn(to next: String?, in layout: InboxLayout) {
        decisionsKept += 1
        open.select(InboxSelection.opens(afterDeciding: next, in: layout), among: store.items)
    }

    private func keepOpen() {
        open.keep(among: store.items, isReadEnded: store.hasReadEnded)
    }

    // MARK: One column

    private var phone: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                aboveTheList
                if isRead { pile(part: .all) } else if isLoading { InboxSkeleton() }
            }
            .padding(Theme.gutter)
        }
        .safeAreaInset(edge: .top, spacing: 0) { noticeLine }
        .refreshable { await reload() }
    }

    // MARK: A list beside the open request

    /// The list on the left, the open request beside it, each scrolling by itself; the top of the list (the search, the conditions) stays.
    private func split(_ layout: InboxLayout) -> some View {
        InboxSplit(layout: layout) {
            VStack(spacing: 0) {
                if isRead { pile(part: .top).padding(.horizontal, Theme.gutter).padding(.top, Theme.spacing).padding(.bottom, 8) }
                ScrollView {
                    VStack(alignment: .leading, spacing: Theme.spacing) {
                        aboveTheList
                        if isRead { pile(part: .list) } else if isLoading { InboxSkeleton() }
                    }
                    .padding(.horizontal, Theme.gutter)
                    .padding(.bottom, Theme.gutter)
                }
                .safeAreaInset(edge: .top, spacing: 0) { noticeLine }
                .refreshable { await reload() }
            }
        } detail: {
            // The request that is opened takes the place of the one that was, by a short cross-fade.
            detail(layout).animation(Motion.fade, value: open.itemID)
        }
    }

    @ViewBuilder
    private func detail(_ layout: InboxLayout) -> some View {
        if let id = open.itemID, let decisionID = DecidedKey.decisionID(in: id) {
            DecidedRequestScreen(store: store, decisionID: decisionID, layout: layout)
                .id(id)
                .transition(.opacity)
        } else if let id = open.itemID {
            RequestDetailScreen(
                store: store, isDeviceReady: pairing?.isReady ?? false, isDeviceChecked: pairing.map(\.hasAnswer) ?? true,
                itemID: id, layout: layout, voice: voice, onMoveOn: { moveOn(to: $0, in: layout) }
            )
            .id(id)
            .transition(.opacity)
        } else {
            Text(Ja.InboxItem.nothingOpen).font(.body).foregroundStyle(.secondary).multilineTextAlignment(.center).padding(Theme.gutter)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    // MARK: What both layouts share

    private var isRead: Bool { store.hasAnswer }
    private var isLoading: Bool { store.readEnd == nil }

    private func reload() async {
        await store.refresh()
        await pairing?.refresh()
    }

    /// What is said above the list: a started recovery, why there is no key, the way to add this phone, and the failures.
    @ViewBuilder
    private var aboveTheList: some View {
        if let words = open.missingWords(isUnread: store.isReadFailing) {
            Text(words).font(.subheadline).wrapping().notice(.secondary)
        }
        banners
    }

    private func pile(part: InboxPile.Part) -> some View {
        InboxPile(
            items: store.items, signatures: store.signatures,
            situation: store.situation, now: Date(), decided: store.decidedRows, recentFailure: store.recentFailure, isSignInEnded: store.outbox.needsSignIn,
            isTotalKnown: store.teamFailures.isEmpty, onSendAgain: { id in Task { await store.outbox.sendAgain(id) } }, onDiscard: { id in store.discardDecision(id) },
            onOpenDecided: { id in open.select(DecidedKey.key(of: id), among: store.items) },
            unread: { store.seen.unread(for: $0) }, part: part, selection: part == .all ? nil : openBinding, controller: inbox,
            approval: approval(of:)
        )
    }

    /// What opens the approval of a change: none until this device is added, or where it does not approve the change.
    private func approval(of item: RootChangeNotice.Item) -> (() -> Void)? {
        guard let approvals, pairing?.isReady == true, approvals.offers(item) else { return nil }
        return { Task { await approvals.open(item) } }
    }

    private var openBinding: Binding<String?> { Binding(get: { open.itemID }, set: { open.select($0, among: store.items) }) }

    /// Says once that the phone that waited was added: it goes after a while, or when a request is opened.
    private func addedNotice(_ pairing: PairingStore) -> some View {
        Text(Ja.Pairing.added).font(.subheadline).wrapping().notice(Theme.good)
            .transition(.opacity)
            .task {
                try? await Task.sleep(for: .seconds(8))
                guard !Task.isCancelled else { return }
                withAnimation { pairing.noteAddedSeen() }
            }
    }

    private var needsAnotherRead: Bool {
        switch pairing?.status {
        case .waiting?, .failed?: true
        default: false
        }
    }

    @ViewBuilder
    private var banners: some View {
        // A started recovery comes first and cannot be hidden: the owner can cancel it only while it waits.
        ForEach(store.recoveries) { RecoveryBanner(notice: $0) }
        if let notice {
            Text(notice).font(.subheadline).foregroundStyle(Theme.danger).wrapping().card()
        }
        if let pairing {
            PairingCard(
                status: pairing.status, isAsking: pairing.isAsking,
                onAdd: { Task { await pairing.requestAdd() } },
                onCheck: { Task { await pairing.refresh() } }
            )
            if pairing.isJustAdded { addedNotice(pairing) }
        }
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(store.isFirstSignIn ? Ja.Desk.notSignedInYet : Ja.Desk.signInEnded).font(.subheadline).wrapping()
                if store.isFirstSignIn {
                    Button(Ja.Desk.signIn, action: onSignInAgain).buttonStyle(.borderedProminent)
                } else {
                    Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
                }
            }
            .card()
        } else if case .failed(let reason) = store.readEnd {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.loadFailed(reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                Button(Ja.Inbox.readAgain) { Task { await store.refresh() } }.buttonStyle(.bordered)
            }
            .card()
        }
        ForEach(store.teamFailures.sorted(by: { $0.key < $1.key }), id: \.key) { team, reason in
            Text(Ja.Desk.unreadableTeam(team, reason: reason)).font(.footnote).foregroundStyle(Theme.warning).wrapping()
        }
    }

    /// The one quiet line over the list, only when a copy could not be renewed or was never read. It is an inset of the scroll view, not a row in it, so that its coming moves the
    /// edge and not the list being read. A read that failed has its own block, so the line is not drawn with it.
    @ViewBuilder
    private var noticeLine: some View {
        if case .failed = store.readEnd {
            EmptyView()
        } else if let line = InboxNotice(teams: store.teams) {
            InboxNoticeLine(notice: line)
        }
    }
}
#endif
