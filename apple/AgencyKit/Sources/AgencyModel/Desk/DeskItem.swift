import AgencyAPI
import Foundation

/// The groups of the pile, in display order.
public enum DeskGroup: Int, CaseIterable, Comparable, Sendable {
    case proposal, question, pendingDecision
    /// The viewer's requests of a kind this app does not know. The node says how to answer them (`answerWith`), so they can be.
    case unrecognized
    /// Requests addressed to someone else.
    case others

    public static func < (left: DeskGroup, right: DeskGroup) -> Bool { left.rawValue < right.rawValue }

    init(_ kind: Request.Kind) {
        switch kind {
        case .proposal: self = .proposal
        case .question: self = .question
        case .pendingDecision: self = .pendingDecision
        case .unknown: self = .unrecognized
        }
    }
}

/// One request on the desk.
public struct DeskItem: Equatable, Identifiable, Sendable {
    /// `<org>:<team>:<request id>`: unique across orgs and teams, the key of the item's draft, and the
    /// `item` of the deep link a notification carries.
    public let id: String
    public let group: DeskGroup
    public let request: Request
    public let org: String
    public let team: String
    public let teamLabel: String
    /// Absent when the request comes from something that is not a person on the team, such as the board.
    public let drafter: PersonStatus?
    /// The person it is addressed to: the viewer when it is theirs, otherwise whoever `to` names.
    public let decider: PersonStatus?
    /// Who drafted it, as a screen draws it: the person's label when the team lists them, else the runtime's name without the
    /// characters that can reorder a line. Finding the person goes by the name as written (`team.person(named:)`), never by this.
    public var drafterName: String { ruleRequest == nil ? (drafter?.label ?? request.shownFrom) : Ja.RuleRequest.drafter }
    /// The title as a screen draws it: the node's own, and for a request of a broken rule the sentence that says which unit and plugin.
    public var title: String { ruleRequest?.title(node: request.title) ?? request.title }
    /// Who wrote each earlier message of the thread, drawn the same way as the drafter and in the same order as `request.thread`: the
    /// person's label when the team lists them, else the runtime's name shown.
    public let threadAuthors: [String]
    /// Whether the reader's own account decided each earlier message, in the same order (its `by` is the account id, never a comparison of the runtime's name with the viewer's, which
    /// one name can stand for more than one member): a comment of their own is no reply to them.
    public let threadIsFromViewer: [Bool]
    /// How many posts it holds: the drafter's first, and every message after it.
    public var postCount: Int { 1 + (request.thread ?? []).count }
    /// How many messages after the first someone else wrote: what the viewer can have missed.
    public var replyCount: Int { threadIsFromViewer.filter { !$0 }.count }
    /// Who it is addressed to, drawn the same way; `nil` when it names no one.
    public var deciderName: String? { decider?.label ?? request.shownTo }
    /// Whether the node lists the request as the viewer's to decide. Only the viewer's can be decided here.
    public let isMine: Bool
    /// The people (not work refs) that are stopped until the request is decided.
    public let blockedPeople: [PersonStatus]
    /// The seat or external party the viewer answers this request for, when it is addressed to one (the node says so, for the
    /// viewer's own requests only).
    public let answersFor: String?
    /// What the node says of it when it filed the request itself for a broken rule; `nil` for every other request.
    public let ruleRequest: RuleRequest?

    /// Whether this app can make the envelope that answers it: the node names the kind of envelope (`answerWith`), and a kind
    /// this app does not know is one it cannot make. A `prioritize` answers no request, so a request that names it (which a node's
    /// view never does) is one that cannot be answered either. Such a request is shown and counted, and answered elsewhere.
    public var isAnswerableHere: Bool { request.answerWith.kind == .answer || request.answerWith.kind == .judge }

    /// A label as a line shows it: without the spaces around it, and none at all when nothing else is left (the node does not send
    /// an empty one, and a line that says nothing is not shown).
    public static func shownLabel(_ label: String) -> String? {
        let trimmed = label.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    public static func key(org: String, team: String, request: String) -> String {
        "\(org):\(team):\(request)"
    }

    /// An item for a request that was decided, to read it as it was: it is nobody's to decide any more, so nothing here says it is the viewer's. `loaded` is the team as the desk read it, when it has: it names
    /// the people who wrote and says which messages of the thread are the viewer's own.
    init(decided request: Request, org: String, team: String, loaded: Team?) {
        id = Self.key(org: org, team: team, request: request.id)
        group = .others
        self.request = request
        self.org = org
        self.team = team
        teamLabel = loaded?.view.label ?? team
        drafter = loaded?.person(named: request.from)
        threadAuthors = (request.thread ?? []).map { message in loaded?.person(named: message.from)?.label ?? message.shownFrom }
        threadIsFromViewer = (request.thread ?? []).map { message in message.by != nil && message.by == loaded?.reader }
        decider = request.to.flatMap { loaded?.person(named: $0) }
        isMine = false
        blockedPeople = request.blocks.compactMap { loaded?.person(named: $0) }
        answersFor = nil
        ruleRequest = nil
    }

    init(team: Team, request: Request) {
        let isMine = team.mine.contains(request.id)
        let addressee = isMine ? team.viewer : request.to
        id = Self.key(org: team.view.org, team: team.view.team, request: request.id)
        group = isMine ? DeskGroup(request.kind) : .others
        self.request = request
        org = team.view.org
        self.team = team.view.team
        teamLabel = team.view.label
        drafter = team.person(named: request.from)
        threadAuthors = (request.thread ?? []).map { message in team.person(named: message.from)?.label ?? message.shownFrom }
        threadIsFromViewer = (request.thread ?? []).map { message in message.by != nil && message.by == team.reader }
        decider = addressee.flatMap(team.person(named:))
        self.isMine = isMine
        blockedPeople = request.blocks.compactMap(team.person(named:))
        answersFor = isMine ? team.relayedFor[request.id].flatMap(Self.shownLabel) : nil
        ruleRequest = team.ruleRequests.contains(request.id) ? RuleRequest(title: request.title, since: request.createdAt) : nil
    }
}

public enum Desk {
    /// Requests from every team, grouped, with the ones that stop the most people first and the
    /// oldest first within that.
    /// - Parameter decided: the items the owner has decided and the node has not yet taken (`DecisionOutbox.decidedItemIDs`): they are
    ///   not waiting for the owner any more, so they are left out until the node's own view agrees.
    public static func openItems(_ teams: [Team], excluding decided: Set<String> = []) -> [DeskItem] {
        let items = teams.flatMap { team in team.view.requests.map { DeskItem(team: team, request: $0) } }.filter { !decided.contains($0.id) }
        // The order is worked out on small keys, not on the items: an item is a large value, and a sort copies what it compares.
        let keys = items.enumerated().map { SortKey(group: $1.group, blockedCount: $1.blockedPeople.count, createdAt: $1.request.createdAt, position: $0) }
        return keys.sorted(by: SortKey.isBefore).map { items[$0.position] }
    }

    /// What orders the pile: the group, then how many are stopped (more first), then the time it was made (oldest first), then where it was read (so equal requests keep their order).
    private struct SortKey {
        let group: DeskGroup
        let blockedCount: Int
        let createdAt: Instant
        let position: Int

        static func isBefore(_ a: SortKey, _ b: SortKey) -> Bool {
            if a.group != b.group { return a.group < b.group }
            if a.blockedCount != b.blockedCount { return a.blockedCount > b.blockedCount }
            if a.createdAt != b.createdAt { return a.createdAt < b.createdAt }
            return a.position < b.position
        }
    }

    /// The item to open after `id` was decided: the next of the viewer's own that this app can answer, in the pile's order, and when
    /// there is none after it, the first from the top; `nil` when nothing else waits for them.
    public static func next(after id: String, in items: [DeskItem]) -> String? {
        let answerable = items.filter { $0.isMine && $0.isAnswerableHere && $0.id != id }
        guard let position = items.firstIndex(where: { $0.id == id }) else { return answerable.first?.id }
        return answerable.first { candidate in items.firstIndex(where: { $0.id == candidate.id }).map { $0 > position } ?? false }?.id
            ?? answerable.first?.id
    }

    /// The requests the viewer has to decide, across every team: the number on the desk's tab and on the app icon.
    public static func waitingCount(_ teams: [Team], excluding decided: Set<String> = []) -> Int {
        // Counted on the requests themselves, without building an item for each: the number is read on every refresh of a screen that shows it. It is the same as
        // `openItems(teams, excluding: decided).filter(\.isMine).count`, which a test keeps true.
        var waiting = 0
        for team in teams {
            for request in team.view.requests where team.mine.contains(request.id) {
                if decided.isEmpty || !decided.contains(DeskItem.key(org: team.view.org, team: team.view.team, request: request.id)) { waiting += 1 }
            }
        }
        return waiting
    }
}
