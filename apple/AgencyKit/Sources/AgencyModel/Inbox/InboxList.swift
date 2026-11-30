import Foundation

/// The kinds of what waits for the owner. What a request is about is a different matter from how the app reads it: a request the app does
/// not know, and a request of the board, wait for a decision all the same.
public enum InboxKind: String, CaseIterable, Sendable {
    /// A request to decide (a proposal).
    case decision
    /// A question for the owner.
    case question
    /// A change the root key's owner has to sign: not a request of a team, so it is not a `DeskItem`.
    case sign

    /// The kind of a group of the pile; none for the requests of other people, which have a group of their own.
    init?(_ group: DeskGroup) {
        switch group {
        case .proposal, .pendingDecision, .unrecognized: self = .decision
        case .question: self = .question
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
    public let sections: [InboxSection]

    /// - Parameters:
    ///   - items: the pile, in its own order (the ones that stop the most people first, the oldest first within that).
    ///   - signatures: the changes that wait for the root key's owner.
    public init(
        items: [DeskItem], signatures: [RootChangeNotice.Item] = [], filter: InboxFilter = .all, groups: [InboxKindGroup] = InboxKindGroups.standard
    ) {
        self.filter = filter
        var sections: [InboxSection] = []
        for group in groups where filter == .all || filter == .group(group.id) {
            let own = items.filter { $0.group != .others && InboxKind($0.group).map(group.kinds.contains) == true }
            let signs = group.kinds.contains(.sign) ? signatures : []
            if !own.isEmpty || !signs.isEmpty { sections.append(InboxSection(key: .group(group.id), heading: group.heading, items: own, signatures: signs)) }
        }
        let others = items.filter { $0.group == .others }
        if filter == .all, !others.isEmpty { sections.append(InboxSection(key: .others, heading: Ja.Inbox.others, items: others, signatures: [])) }
        self.sections = sections
    }

    public var isEmpty: Bool { sections.isEmpty }
    /// Whether what the owner chose (a kind) is why nothing is shown: the screen then says so, and offers to take it off.
    public var isNarrowed: Bool { filter != .all }
}

/// Which groups of the inbox the owner folded. A folded group still shows its count.
public struct InboxFolds: Equatable, Sendable {
    public private(set) var folded: Set<InboxSection.Key> = []

    public init() {}

    public func isFolded(_ key: InboxSection.Key) -> Bool { folded.contains(key) }

    public mutating func toggle(_ key: InboxSection.Key) {
        if !folded.insert(key).inserted { folded.remove(key) }
    }
}
