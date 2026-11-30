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
    var recent: [DecisionEntry] = []
    var recentFailure: String?
    var groups = InboxKindGroups.standard
    /// How many replies of a request the owner has not seen; none when nothing is kept.
    var unread: (DeskItem) -> Int = { _ in 0 }
    /// Draws the cards without links, for renderings made outside a navigation stack.
    var isStatic = false
    @State private var filter: InboxFilter
    @State private var query: InboxQuery
    @State private var folds: InboxFolds
    @State private var isFilterOpen: Bool

    init(
        items: [DeskItem], signatures: [RootChangeNotice.Item] = [], situation: Situation, now: Date, recent: [DecisionEntry] = [], recentFailure: String? = nil,
        groups: [InboxKindGroup] = InboxKindGroups.standard, unread: @escaping (DeskItem) -> Int = { _ in 0 }, filter: InboxFilter = .all, query: InboxQuery = InboxQuery(), folds: InboxFolds = InboxFolds(),
        isFilterOpen: Bool = false, isStatic: Bool = false
    ) {
        self.items = items
        self.signatures = signatures
        self.situation = situation
        self.now = now
        self.recent = recent
        self.recentFailure = recentFailure
        self.groups = groups
        self.unread = unread
        self.isStatic = isStatic
        _filter = State(initialValue: filter)
        _query = State(initialValue: query)
        _folds = State(initialValue: folds)
        _isFilterOpen = State(initialValue: isFilterOpen)
    }

    private var list: InboxList { InboxList(items: items, signatures: signatures, filter: filter, query: query, groups: groups) }
    /// What the same conditions leave of the decisions made lately: they are shown with every kind, and the kind chosen takes them off.
    private var shownRecent: [DecisionEntry] { filter == .all ? recent.filter(query.matches) : [] }
    private func isFolded(_ key: InboxSection.Key) -> Bool { folds.isFolded(key, isSearching: query.isSearching) }

    private var places: [(org: String, teams: [String])] {
        var teams: [String: [String]] = [:]
        for item in items where !teams[item.org, default: []].contains(item.team) { teams[item.org, default: []].append(item.team) }
        for change in signatures where teams[change.orgID] == nil { teams[change.orgID] = [] }
        return teams.keys.sorted().map { (org: $0, teams: teams[$0, default: []].sorted()) }
    }

    private var drafters: [String] { Array(Set(items.filter(\.isMine).map(\.drafterName))).sorted() }

    var body: some View {
        let list = list
        let presentation = list.presentation(decidedCount: shownRecent.count, hasDecidedFailure: recentFailure != nil)
        return VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(InboxSummary(situation: situation, signatures: signatures.count).sentence).font(.subheadline).wrapping()
            InboxSearchRow(text: $query.text, chosenCount: query.chosenCount, isFilterOpen: $isFilterOpen, isStatic: isStatic)
            if isFilterOpen { InboxFilterPanel(query: $query, places: places, drafters: drafters) }
            InboxConditionRow(
                query: query, matchCount: list.matchCount, totalCount: list.totalCount,
                onDrop: { query.drop($0) }, onClear: { query = InboxQuery() }
            )
            kinds
            if presentation.isNothing { nothing(list) } else { ForEach(list.sections) { section($0) } }
            if presentation.showsDecided { recentSection }
        }
    }

    private var kinds: some View {
        InboxKindChips(filter: $filter, groups: groups)
    }

    private func nothing(_ list: InboxList) -> some View {
        VStack(spacing: 10) {
            Image(systemName: "tray").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(list.isNarrowed ? Ja.Inbox.noMatchTitle : Ja.Inbox.emptyTitle).font(.headline).multilineTextAlignment(.center)
            Text(list.isNarrowed ? Ja.Inbox.noMatchText : Ja.Inbox.emptyText).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if list.isNarrowed {
                Button(Ja.Inbox.clearConditions) { filter = .all; query = InboxQuery() }.buttonStyle(.bordered)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 28)
    }

    @ViewBuilder
    private func header(_ key: InboxSection.Key, _ heading: String, count: Int) -> some View {
        let isFolded = isFolded(key)
        Button {
            folds.toggle(key)
        } label: {
            HStack(spacing: 8) {
                Image(systemName: isFolded ? "chevron.right" : "chevron.down").font(.caption).foregroundStyle(.secondary).frame(width: 12).accessibilityHidden(true)
                Text(heading).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                Text("\(count)").font(.subheadline.monospacedDigit()).foregroundStyle(.secondary)
                Spacer(minLength: 0)
            }
            .padding(.top, 8)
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
            ForEach(section.signatures) { SignatureCard(item: $0, now: now, words: query.words) }
            ForEach(section.items) { item in
                let card = InboxCard(item: item, now: now, words: query.words, unreadReplies: unread(item))
                if isStatic { card } else { NavigationLink(value: item.id) { card }.buttonStyle(.plain) }
            }
        }
    }

    @ViewBuilder
    private var recentSection: some View {
        header(.recent, Ja.Inbox.recent, count: shownRecent.count)
        if !isFolded(.recent) { RecentDecisions(entries: shownRecent, failure: recentFailure, now: now) }
    }
}
#endif
