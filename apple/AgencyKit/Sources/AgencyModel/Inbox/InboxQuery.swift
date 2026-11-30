import AgencyAPI
import Foundation

/// A place the inbox can be narrowed to: a whole org, or one of its teams.
public struct InboxPlace: Hashable, Comparable, Sendable {
    public let org: String
    /// `nil` for the whole org.
    public let team: String?

    public init(org: String, team: String? = nil) {
        self.org = org
        self.team = team
    }

    public func contains(org: String, team: String?) -> Bool {
        self.org == org && (self.team == nil || self.team == team)
    }

    public static func < (left: InboxPlace, right: InboxPlace) -> Bool {
        (left.org, left.team ?? "") < (right.org, right.team ?? "")
    }
}

/// One thing the owner narrowed the inbox by, as a chip that can be taken off.
public enum InboxCondition: Hashable, Identifiable, Sendable {
    case text(String)
    case place(InboxPlace)
    case drafter(String)

    public var id: Self { self }
}

/// What the owner asked the inbox to show: words, places (several), and drafters (several). A request has to match all three kinds of
/// condition; within places, and within drafters, any one is enough.
public struct InboxQuery: Equatable, Sendable {
    public var text = ""
    public var places: Set<InboxPlace> = []
    public var drafters: Set<String> = []

    public init(text: String = "", places: Set<InboxPlace> = [], drafters: Set<String> = []) {
        self.text = text
        self.places = places
        self.drafters = drafters
    }

    /// The words to look for, without the spaces around them.
    public var words: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    public var isSearching: Bool { !words.isEmpty }
    /// How many places and drafters are chosen: the number on the button of the filters.
    public var chosenCount: Int { places.count + drafters.count }
    public var isActive: Bool { isSearching || chosenCount > 0 }

    /// What is applied, in the order a person reads it: the words, the places, the drafters.
    public var conditions: [InboxCondition] {
        (isSearching ? [.text(words)] : []) + places.sorted().map(InboxCondition.place) + drafters.sorted().map(InboxCondition.drafter)
    }

    public mutating func drop(_ condition: InboxCondition) {
        switch condition {
        case .text: text = ""
        case .place(let place): places.remove(place)
        case .drafter(let name): drafters.remove(name)
        }
    }

    public mutating func toggle(_ place: InboxPlace) {
        if !places.insert(place).inserted { places.remove(place) }
    }

    public mutating func toggle(drafter: String) {
        if !drafters.insert(drafter).inserted { drafters.remove(drafter) }
    }

    func allows(org: String, team: String?) -> Bool {
        places.isEmpty || places.contains { $0.contains(org: org, team: team) }
    }

    // MARK: Words

    /// Whether `text` holds the words, ignoring case, width and accents.
    static func contains(_ text: String, _ words: String) -> Bool {
        text.range(of: words, options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive]) != nil
    }

    public func matches(_ item: DeskItem) -> Bool {
        guard allows(org: item.org, team: item.team) else { return false }
        if !drafters.isEmpty, !drafters.contains(item.drafterName) { return false }
        return !isSearching || InboxHit.holds(item, words)
    }

    public func matches(_ change: RootChangeNotice.Item) -> Bool {
        // A change to sign is no team's and nobody's draft: a drafter cannot say it matches, and of the places only an org as a whole does.
        guard drafters.isEmpty, allows(org: change.orgID, team: nil) else { return false }
        return !isSearching || Self.contains(change.what, words) || Self.contains(change.org, words)
    }

    public func matches(_ entry: DecisionEntry) -> Bool {
        guard drafters.isEmpty, allows(org: entry.org, team: entry.team) else { return false }
        return !isSearching || [entry.title ?? entry.target, entry.choiceLabel ?? "", entry.text].contains { Self.contains($0, words) }
    }
}

/// Where a search found its words when the title does not hold them: the newest post that does, so that a card says why it is there.
public struct InboxHit: Equatable, Sendable {
    /// Who wrote the post.
    public let who: String
    /// The part of the post around the words, cut to a short length.
    public let excerpt: String

    static let before = 14
    static let length = 56

    static func holds(_ item: DeskItem, _ words: String) -> Bool {
        let request = item.request
        let own = [request.title, request.context, item.org, item.team, item.teamLabel, item.drafterName]
        return own.contains { InboxQuery.contains($0, words) } || (request.thread ?? []).contains { InboxQuery.contains($0.text, words) }
    }

    /// `nil` when the title holds the words (the card shows them there), or when no post does.
    public init?(of item: DeskItem, words: String) {
        guard !words.isEmpty, !InboxQuery.contains(item.request.title, words) else { return nil }
        let thread = item.request.thread ?? []
        let posts = zip(thread.indices, thread).reversed().map { (who: item.threadAuthors.indices.contains($0.0) ? item.threadAuthors[$0.0] : $0.1.shownFrom, text: $0.1.text) }
            + [(who: item.drafterName, text: item.request.context)]
        guard let post = posts.first(where: { InboxQuery.contains($0.text, words) }) else { return nil }
        who = post.who
        excerpt = Self.excerpt(of: post.text, around: words)
    }

    static func excerpt(of text: String, around words: String) -> String {
        let flat = text.replacingOccurrences(of: "\n", with: " ")
        guard let range = flat.range(of: words, options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive]) else { return String(flat.prefix(length)) }
        let start = flat.index(range.lowerBound, offsetBy: -before, limitedBy: flat.startIndex) ?? flat.startIndex
        // Never shorter than the words with some of what follows them, so that long words are not cut in the middle.
        let shortEnd = flat.index(start, offsetBy: length, limitedBy: flat.endIndex) ?? flat.endIndex
        let afterWords = flat.index(range.upperBound, offsetBy: before, limitedBy: flat.endIndex) ?? flat.endIndex
        let end = max(shortEnd, afterWords)
        return (start > flat.startIndex ? "…" : "") + flat[start..<end] + (end < flat.endIndex ? "…" : "")
    }
}
