import AgencyAPI
import AgencyProtocol
import Foundation

extension PendingDecision {
    /// Whether it sets a ticket's priority: it answers no request, and no draft is given back for it.
    public var isPriority: Bool { kind == DecisionEnvelope.Kind.prioritize.rawValue }

    /// The key of a priority decision, as `itemID` of its entry: its own, so that it never keeps a request off the pile, and one ticket has at
    /// most one kept at a time.
    public static func priorityItemID(org: String, team: String, target: String) -> String { "priority:\(org)/\(team)/\(target)" }

    /// What the tray says was chosen: that it is a comment, the priority, or the option.
    public var chosenWords: String? {
        if isComment { return Ja.Recent.commented }
        if isPriority { return choiceLabel.map(Ja.Tickets.chosePriority) }
        return choiceLabel.map(Ja.Recent.chose)
    }

    /// What the tray says of a failure: the app's own words for a refusal of a priority that it has words for, and what the node said otherwise.
    public func shownReason(of failure: Failure) -> String {
        guard !failure.isExpired else { return "" }
        guard isPriority else { return failure.reason }
        return Ja.Tickets.refusal(status: failure.status, reason: failure.reason) ?? failure.reason
    }
}

extension DecisionEntry {
    /// What the decision log says was decided: a priority is told as one, never as a choice.
    public var summaryWords: String? {
        if kind == .prioritize { return priorityWords }
        if let label = choiceLabel ?? choice {
            return [Ja.Recent.chose(label), text].filter { !$0.isEmpty }.joined(separator: " ")
        }
        return text.isEmpty ? nil : "\(Ja.Recent.commented) \(text)"
    }

    private var priorityWords: String? {
        guard let choice else { return nil }
        guard let pick = PriorityChoice(rawValue: choice) else { return Ja.Tickets.loggedSet(ticket: target, priority: choice) }
        return pick == .clear ? Ja.Tickets.loggedCleared(ticket: target) : Ja.Tickets.loggedSet(ticket: target, priority: Ja.Tickets.choiceLabel(pick))
    }
}
