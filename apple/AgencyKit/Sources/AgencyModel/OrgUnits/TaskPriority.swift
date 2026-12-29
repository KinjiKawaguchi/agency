import AgencyAPI
import Foundation

/// Whether the priority of a task can be decided from its detail (`web/src/pages/org-chart/ui/tabs/tasks/PriorityRow.tsx`, `usePrioritySender`).
public enum PriorityAvailability: Equatable, Sendable {
    /// The board gave the task a place for it and the node takes priorities: a choice of five.
    case choosable
    /// Known to be impossible from here: the board gave no place for it, or the node says it does not take priorities. Said with a small sentence.
    case cannotChange
    /// Not known yet (the node's `about` is not read, or could not be): nothing is offered and nothing is claimed.
    case unknown
}

extension PriorityChoice {
    /// The five that the detail offers: not the one that clears the task's own priority.
    public static let inDetail: [PriorityChoice] = [.highest, .high, .medium, .low, .deferred]

    /// The priority this choice sets, as the list says priorities.
    public var priority: TicketPriority? {
        switch self {
        case .highest: .highest
        case .high: .high
        case .medium: .medium
        case .low: .low
        case .deferred: .deferred
        case .clear: nil
        }
    }

    /// Whether this is the priority the row already shows.
    func matches(_ priority: TicketPriority?) -> Bool {
        switch (self, priority) {
        case (.highest, .highest?), (.high, .high?), (.medium, .medium?), (.low, .low?), (.deferred, .deferred?): true
        default: false
        }
    }
}

/// What the priority row of a task says besides its value (`web/src/pages/org-chart/ui/tabs/tasks/PriorityRow.tsx`).
public enum TaskPriorityRow {
    /// The entry of the menu that clears the task's own priority, with its words: offered only for a task that has a value of its own. A task in a project then takes the project's, and
    /// says so; one in no project has none.
    public static func clearEntry(of task: UnitTask) -> String? {
        guard TicketsOrder.source(of: task.ticket) == .own else { return nil }
        return task.project == nil ? Ja.UnitTasks.Detail.clear : Ja.UnitTasks.Detail.clearToProject
    }

    /// Whether the row says that the work is not handed out: its effective priority is deferred, or there is none. A priority this app does not know says nothing.
    public static func isNotHandedOut(_ ticket: Ticket) -> Bool {
        guard let effective = ticket.effectivePriority else { return true }
        return effective == .deferred
    }
}

extension TicketsStore {
    /// Whether the priority of `task` can be decided from its detail. A store that cannot keep a decision is not asked to offer one.
    public func priorityAvailability(of task: UnitTask) -> PriorityAvailability {
        guard task.ticket.prioritizeWith != nil else { return .cannotChange }
        switch listsPrioritize {
        case true?: return hasDecisionOutbox ? .choosable : .unknown
        case false?: return .cannotChange
        case nil: return .unknown
        }
    }

    /// Decides the priority of `task`. The value the row already shows is not decided again: nothing is signed.
    public func setPriority(_ choice: PriorityChoice, of task: UnitTask, in org: String) async {
        guard !choice.matches(task.ticket.effectivePriority) else { return }
        await setPriority(choice, of: TicketLine(org: org, team: task.team, ticket: task.ticket))
    }

    /// Whether this task's pick is being signed now.
    public func isSettingPriority(of task: UnitTask) -> Bool { settingPriority.contains(TicketLine(org: "", team: task.team, ticket: task.ticket).id) }

    /// Why the last pick was not sent, when it was a pick for `task`.
    public func priorityFailure(of task: UnitTask) -> String? {
        priorityFailureTicket == TicketLine(org: "", team: task.team, ticket: task.ticket).id ? priorityFailure : nil
    }

    /// What the row says while the decision for its priority is kept on the device and the node has not taken it: that it is being sent, when the next try is if it waits for one, or that it
    /// could not be sent when the node refused it for good. `nil` when none is kept. One decision is kept for one task, so a second pick replaces the first and the line never stacks.
    public func keptPriorityLine(of task: UnitTask, in org: String, now: Date) -> String? {
        guard let target = task.ticket.prioritizeWith, let entry = keptDecision(org: org, team: task.team, target: target) else { return nil }
        if entry.isFinallyRefused { return Ja.Tickets.notSent }
        if !isSending(entry), let next = entry.nextAttemptAt, next > now { return Ja.Outbox.retrying(nextInSeconds: WireNumber.rounded(next.timeIntervalSince(now), .up)) }
        return Ja.Outbox.sending
    }
}
