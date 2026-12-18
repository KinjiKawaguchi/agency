import Foundation

/// The kinds of what waits for the owner. Every request is one kind, whatever it is about: the owner (2026-12-17) does not tell a question
/// and a decision apart in the inbox, since both wait for the member's answer in the same way. How the app answers one (a reply or a
/// decision) still follows the request's own kind (`DeskGroup`).
public enum InboxKind: String, CaseIterable, Sendable {
    /// A request of a team: a proposal, a question, a request of the board, or a kind the app does not know.
    case request
    /// A change the root key's owner has to sign: not a request of a team, so it is not a `DeskItem`.
    case sign

    /// The kind of a group of the pile; none for the requests of other people, which have a group of their own.
    init?(_ group: DeskGroup) {
        switch group {
        case .proposal, .pendingDecision, .unrecognized, .question: self = .request
        case .others: return nil
        }
    }
}

/// Kinds that the inbox shows under one heading, and on one button of its filter.
public struct InboxKindGroup: Identifiable, Equatable, Sendable {
    public let kinds: [InboxKind]
    public let heading: String

    public var id: String { kinds.map(\.rawValue).joined(separator: "+") }

    public init(kinds: [InboxKind], heading: String) {
        self.kinds = kinds
        self.heading = heading
    }
}

/// How the kinds are put under headings: the one place to change when the owner decides to join two of them (a question and a decision
/// under one heading) or to split one. The web's has the same name (`inboxKindGroups`).
public enum InboxKindGroups {
    public static let standard: [InboxKindGroup] = InboxKind.allCases.map { InboxKindGroup(kinds: [$0], heading: Ja.Inbox.heading($0)) }
}

extension InboxKindGroups {
    /// The heading a request is under, as the setting says; none for a request of someone else, which is no kind of what is asked of the owner.
    public static func heading(of item: DeskItem, in groups: [InboxKindGroup] = standard) -> String? {
        guard let kind = InboxKind(item.group) else { return nil }
        return groups.first { $0.kinds.contains(kind) }?.heading
    }
}

/// Which group of the inbox is shown: all of them, or one.
public enum InboxFilter: Hashable, Sendable {
    case all
    case group(InboxKindGroup.ID)
}

/// One group of the inbox: a heading with how many it holds, and its cards.
public struct InboxSection: Identifiable, Equatable, Sendable {
    public enum Key: Hashable, Sendable {
        case group(InboxKindGroup.ID)
        /// What waits for someone else: it can be read and not answered.
        case others
        /// What the owner decided lately.
        case recent
    }

    public let key: Key
    public let heading: String
    public let items: [DeskItem]
    public let signatures: [RootChangeNotice.Item]

    public var id: Key { key }
    /// How many cards it holds. The heading shows it folded or not.
    public var count: Int { items.count + signatures.count }
}

/// What the inbox shows: the requests and the changes to sign, in groups by kind, and what it says when there are none.
public struct InboxList: Equatable, Sendable {
    public let filter: InboxFilter
    public let query: InboxQuery
    public let sections: [InboxSection]
    /// How many requests and changes to sign wait in all, before the owner narrowed anything: the "of N" under the conditions.
    public let totalCount: Int

    /// - Parameters:
    ///   - items: the pile, in its own order (the ones that stop the most people first, the oldest first within that).
    ///   - signatures: the changes that wait for the root key's owner.
    ///   - query: the words, places and drafters the owner asked for.
    public init(
        items: [DeskItem], signatures: [RootChangeNotice.Item] = [], filter: InboxFilter = .all, query: InboxQuery = InboxQuery(),
        groups: [InboxKindGroup] = InboxKindGroups.standard
    ) {
        self.filter = filter
        self.query = query
        totalCount = items.filter { $0.group != .others }.count + signatures.count
        let items = items.filter(query.matches)
        let signatures = signatures.filter(query.matches)
        var sections: [InboxSection] = []
        for group in groups where filter == .all || filter == .group(group.id) {
            // A closure over a local, not `group.kinds.contains` passed on: the optimizer reads the array of that reference from nothing and the app ends.
            let kinds = group.kinds
            let own = items.filter { $0.group != .others && InboxKind($0.group).map { kinds.contains($0) } == true }
            let signs = kinds.contains(.sign) ? signatures : []
            if !own.isEmpty || !signs.isEmpty { sections.append(InboxSection(key: .group(group.id), heading: group.heading, items: own, signatures: signs)) }
        }
        let others = items.filter { $0.group == .others }
        if filter == .all, !others.isEmpty { sections.append(InboxSection(key: .others, heading: Ja.Inbox.others, items: others, signatures: [])) }
        self.sections = sections
    }

    public var isEmpty: Bool { sections.isEmpty }

    /// What the inbox draws below the groups of requests, in the four cases of a kind chosen or not and of decisions lately made or not: the group of
    /// what was decided lately (and why it could not be read) is shown with every kind and with none chosen only, except a decision that did not get through,
    /// which is always shown; and when no group is shown at all, the inbox says there is nothing (or that the conditions leave nothing) and not a bare choice
    /// of buttons.
    public struct Presentation: Equatable, Sendable {
        public let showsDecided: Bool
        public let isNothing: Bool
    }

    /// - Parameters:
    ///   - decidedCount: how many decisions made lately are left to show (`DecidedRows.shown`).
    ///   - hasFailedDecision: one of them did not get through, which no kind, word or place hides.
    ///   - hasDecidedFailure: the list of decisions made lately could not be read.
    public func presentation(decidedCount: Int, hasFailedDecision: Bool, hasDecidedFailure: Bool) -> Presentation {
        let showsDecided = hasFailedDecision || (filter == .all && (decidedCount > 0 || hasDecidedFailure))
        return Presentation(showsDecided: showsDecided, isNothing: sections.isEmpty && !showsDecided)
    }
    /// How many requests and changes to sign are shown (the requests of other people are not counted: they are not waiting for the owner).
    public var matchCount: Int { sections.filter { $0.key != .others }.reduce(0) { $0 + $1.count } }
    /// The line under the conditions: none match, or how many do, and of how many in all. The total is the count of what the desk holds, so it is said only when every team
    /// has been read (`isTotalKnown`); while a team could not be read, only the count that is known is said.
    public func appliedLine(isTotalKnown: Bool) -> String {
        if matchCount == 0 { return Ja.Inbox.noMatches }
        return isTotalKnown ? Ja.Inbox.matches(matchCount, of: totalCount) : Ja.Inbox.matching(matchCount)
    }

    /// Whether what the owner chose (a kind, words, a place, a drafter) is why nothing is shown: the screen then says so, and offers to take it off.
    public var isNarrowed: Bool { filter != .all || query.isActive }
}

/// Which groups of the inbox the owner folded. A folded group still shows its count.
public struct InboxFolds: Equatable, Sendable {
    public private(set) var folded: Set<InboxSection.Key> = []

    public init() {}

    /// - Parameter isSearching: a group folded opens while the owner searches, so that nothing found stays hidden.
    public func isFolded(_ key: InboxSection.Key, isSearching: Bool = false) -> Bool { !isSearching && folded.contains(key) }

    public mutating func toggle(_ key: InboxSection.Key) {
        if !folded.insert(key).inserted { folded.remove(key) }
    }
}
