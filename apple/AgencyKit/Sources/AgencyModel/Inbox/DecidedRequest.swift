import AgencyAPI
import AgencyProtocol
import Foundation

/// A recent decision, opened to read: the request it answered as the node kept it, the options with the one chosen marked, and the words sent with the decision. Nothing here can be
/// decided or sent: it is what was decided.
public struct DecidedRequest: Equatable, Sendable {
    public struct Option: Equatable, Sendable, Identifiable {
        public let option: RequestOption
        public let isChosen: Bool
        public var id: String { option.key }
    }

    public let entry: DecisionEntry
    /// The request, to read as the open ones are; `nil` when the node did not keep it (a decision made before it kept them, a priority, a team it had not read).
    public let item: DeskItem?

    public init(entry: DecisionEntry, loaded: Team?) {
        self.entry = entry
        item = entry.request.map { DeskItem(decided: $0, org: entry.org, team: entry.team, loaded: loaded) }
    }

    /// The request's title as it was, else the one the log kept, else what the decision answered.
    public var title: String { entry.request?.title ?? entry.title ?? NodeLabel.shown(entry.target) }

    /// The request's options with the chosen one marked; none when the request is not kept.
    public var options: [Option] { (entry.request?.options ?? []).map { Option(option: $0, isChosen: $0.key == entry.choice) } }

    /// What was chosen, when no option shown is it: the request is not kept, or it no longer has the option.
    public var chosenLine: String? {
        guard let choice = entry.choice, !options.contains(where: \.isChosen) else { return nil }
        return entry.choiceLabel ?? NodeLabel.shown(choice)
    }

    /// The words sent with the decision, and whether they were a comment alone; `nil` when none were written.
    public var words: (text: String, isComment: Bool)? {
        entry.text.isEmpty ? nil : (entry.text, entry.isComment)
    }

    public var isRefused: Bool {
        if case .refused = entry.state { true } else { false }
    }

    public static func == (left: DecidedRequest, right: DecidedRequest) -> Bool { left.entry == right.entry && left.item == right.item }
}

/// What reading one recent decision came to.
public enum DecidedReading: Equatable, Sendable {
    case read(DecidedRequest)
    /// The node does not have it any more: it keeps the last 500.
    case missing
    case unreadable(String)
}
