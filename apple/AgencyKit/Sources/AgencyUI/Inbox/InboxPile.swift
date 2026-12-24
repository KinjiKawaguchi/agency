#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The inbox: how many requests wait and how many members are waiting for the owner, a choice of kind, and the requests in groups the
/// owner can fold. The content only: the screen around it adds navigation, pull to reload and the banners.
struct InboxPile: View {
    let items: [DeskItem]
    let signatures: [RootChangeNotice.Item]
    let situation: Situation
    let now: Date
    /// What the owner decided lately, and why that could not be read: the inbox's last group, which the same conditions narrow.
    var decided: [DecidedRow] = []
    /// The Access sign-in has ended: the decisions kept on the device wait for it, and the group of what was decided says so.
    var isSignInEnded = false
    var recentFailure: String?
    /// Whether every team has been read, so that the count of all the requests is the node's and not only what was read.
    var isTotalKnown = true
    var onSendAgain: (String) -> Void = { _ in }
    var onDiscard: (String) -> Void = { _ in }
    /// Opens a recent decision the node lists; `nil` in a rendering where a row is only a line.
    var onOpenDecided: ((String) -> Void)?
    var groups = InboxKindGroups.standard
    /// How many replies of a request the owner has not seen; none when nothing is kept.
    var unread: (DeskItem) -> Int = { _ in 0 }
    /// What opens the approval of a change that waits for the root key; `nil` for one this device does not approve.
    var approval: (RootChangeNotice.Item) -> (() -> Void)? = { _ in nil }
    /// Draws the cards without links, for renderings made outside a navigation stack.
    var isStatic = false
    /// Which part is drawn: the whole inbox, or (in a wide layout) the top that stays, or the list that scrolls under it.
    var part: Part = .all
    /// The request that is open beside the list in a wide layout; its card is marked and a tap opens another. `nil` in one column, where a card is a link.
    var selection: Binding<String?>?
    @Bindable private var controller: InboxController

    enum Part { case all, top, list }

    init(
        items: [DeskItem], signatures: [RootChangeNotice.Item] = [], situation: Situation, now: Date, decided: [DecidedRow] = [], recentFailure: String? = nil, isSignInEnded: Bool = false, isTotalKnown: Bool = true,
        onSendAgain: @escaping (String) -> Void = { _ in }, onDiscard: @escaping (String) -> Void = { _ in }, onOpenDecided: ((String) -> Void)? = nil,
        groups: [InboxKindGroup] = InboxKindGroups.standard, unread: @escaping (DeskItem) -> Int = { _ in 0 }, filter: InboxFilter = .all, query: InboxQuery = InboxQuery(), folds: InboxFolds = InboxFolds(),
        isFilterOpen: Bool = false, isStatic: Bool = false, part: Part = .all, selection: Binding<String?>? = nil, controller: InboxController? = nil,
        approval: @escaping (RootChangeNotice.Item) -> (() -> Void)? = { _ in nil }
    ) {
        self.items = items
        self.signatures = signatures
        self.situation = situation
        self.now = now
        self.decided = decided
        self.isSignInEnded = isSignInEnded
        self.recentFailure = recentFailure
        self.isTotalKnown = isTotalKnown
        self.onSendAgain = onSendAgain
        self.onDiscard = onDiscard
        self.onOpenDecided = onOpenDecided
        self.groups = groups
        self.unread = unread
        self.isStatic = isStatic
        self.part = part
        self.selection = selection
        self.approval = approval
        _controller = Bindable(controller ?? InboxController(filter: filter, query: query, folds: folds, isFilterOpen: isFilterOpen))
    }

    private var filter: InboxFilter { controller.filter }
    private var query: InboxQuery { controller.query }
    private var list: InboxList { InboxList(items: items, signatures: signatures, filter: filter, query: query, groups: groups) }
    /// What the same conditions leave of the decisions made lately: they are shown with every kind, and the kind chosen takes them off, except those that did
    /// not get through, which nothing takes off.
    private var shownRecent: [DecidedRow] { DecidedRows.shown(decided, filter: filter, query: query) }
    private func isFolded(_ key: InboxSection.Key) -> Bool { controller.folds.isFolded(key, isSearching: query.isSearching) }

    private var places: [(org: String, teams: [String])] {
        var teams: [String: [String]] = [:]
        for item in items where !teams[item.org, default: []].contains(item.team) { teams[item.org, default: []].append(item.team) }
        for change in signatures where teams[change.orgID] == nil { teams[change.orgID] = [] }
        return teams.keys.sorted().map { (org: $0, teams: teams[$0, default: []].sorted()) }
    }

    private var drafters: [String] { Array(Set(items.filter(\.isMine).map(\.drafterName))).sorted() }

    var body: some View {
        let list = list
        return VStack(alignment: .leading, spacing: Theme.spacing) {
            if part != .list { top(list) }
            if part != .top { listBody(list) }
        }
    }

    /// The filter and search icons with the conditions, and the choice of kind: what stays in view in a wide layout while the list scrolls.
    private func top(_ list: InboxList) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            InboxFilterBand(query: $controller.query, line: list.appliedLine(isTotalKnown: isTotalKnown), isFilterOpen: $controller.isFilterOpen, isStatic: isStatic)
            if controller.isFilterOpen { InboxFilterPanel(query: $controller.query, places: places, drafters: drafters).transition(.opacity) }
            InboxKindChips(filter: $controller.filter, groups: groups)
        }
        .moves(with: controller.isFilterOpen)
    }

    private func listBody(_ list: InboxList) -> some View {
        let presentation = list.presentation(decidedCount: shownRecent.count, hasFailedDecision: shownRecent.contains(where: \.isFailed), hasDecidedFailure: recentFailure != nil)
        return VStack(alignment: .leading, spacing: Theme.spacing) {
            if presentation.isNothing { nothing(list) } else { ForEach(list.sections) { section($0) } }
            if presentation.showsDecided { recentSection }
        }
        // A row that leaves or arrives and a group that folds move the rows under them with the spring.
        .moves(with: Shape(rows: list.sections.map { $0.items.map(\.id) }, folds: controller.folds))
    }

    /// What the list's motion follows: which rows there are and which groups are folded.
    private struct Shape: Equatable {
        let rows: [[String]]
        let folds: InboxFolds
    }

    private func nothing(_ list: InboxList) -> some View {
        VStack(spacing: 10) {
            Image(systemName: "tray").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(list.isNarrowed ? Ja.Inbox.noMatchTitle : Ja.Inbox.emptyTitle).font(.headline).multilineTextAlignment(.center)
            Text(list.isNarrowed ? Ja.Inbox.noMatchText : Ja.Inbox.emptyText).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if list.isNarrowed {
                Button(Ja.Inbox.clearConditions) { controller.clearAll() }.buttonStyle(.bordered)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 28)
    }

    @ViewBuilder
    private func header(_ key: InboxSection.Key, _ heading: String, count: Int) -> some View {
        let isFolded = isFolded(key)
        Button {
            controller.folds.toggle(key)
        } label: {
            HStack(spacing: 8) {
                Image(systemName: isFolded ? "chevron.right" : "chevron.down").font(.caption).foregroundStyle(.secondary).frame(width: 12).accessibilityHidden(true)
                Text(heading).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                Text("\(count)").font(.subheadline.monospacedDigit()).foregroundStyle(.secondary)
                Spacer(minLength: 0)
            }
            // The heading sits at the foot of a touch area of `Theme.minTarget`; the space above it is part of the control.
            .frame(minHeight: Theme.minTarget, alignment: .bottom)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // While the owner searches every group is open, and a tap on a heading would change nothing the owner can see.
        .disabled(query.isSearching)
        .accessibilityLabel(isFolded ? Ja.Inbox.foldedGroup(heading, count: count) : Ja.Inbox.openGroup(heading, count: count))
        .accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder
    private func section(_ section: InboxSection) -> some View {
        header(section.key, section.heading, count: section.count)
        if !isFolded(section.key) {
            ForEach(section.signatures) { SignatureCard(item: $0, now: now, words: query.words, onApprove: approval($0)) }
            ForEach(section.items) { item in
                let card = InboxCard(item: item, now: now, words: query.words, unreadReplies: unread(item), isSelected: selection?.wrappedValue == item.id)
                Group {
                    if isStatic {
                        card
                    } else if let selection {
                        Button { selection.wrappedValue = item.id } label: { card }.buttonStyle(.plain)
                    } else {
                        NavigationLink(value: item.id) { card }.buttonStyle(.plain)
                    }
                }
                .transition(.opacity)
            }
        }
    }

    @ViewBuilder
    private var recentSection: some View {
        header(.recent, Ja.Inbox.recent, count: shownRecent.count)
        if !isFolded(.recent) || shownRecent.contains(where: \.isFailed) {
            DecidedRowsView(rows: DecidedRows.visible(shownRecent, isFolded: isFolded(.recent)), failure: recentFailure, now: now, isSignInEnded: isSignInEnded, onSendAgain: onSendAgain, onDiscard: onDiscard, onOpen: onOpenDecided, words: query.words)
        }
    }
}
#endif
